//! Parte que conversa com o Windows. A chave privada nunca passa por aqui: só o Windows a usa.

use std::ffi::c_void;
use std::path::Path;

use chrono::{DateTime, Local, NaiveDate, Utc};
use windows::Win32::Foundation::{ERROR_INVALID_PASSWORD, FILETIME};
use windows::Win32::Security::Cryptography::UI::CryptUIDlgSelectCertificateFromStore;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::{PCWSTR, w};

use super::{Certificado, Validade, identificar};
use crate::erro::{Erro, Resultado};

/// Repositório aberto, fechado ao sair de uso.
struct Repositorio(HCERTSTORE);

impl Repositorio {
    fn do_usuario(nome: PCWSTR) -> Resultado<Self> {
        Ok(Self(
            unsafe { CertOpenSystemStoreW(None, nome) }.map_err(falha)?,
        ))
    }

    fn pessoal() -> Resultado<Self> {
        Self::do_usuario(w!("MY"))
    }

    fn em_memoria() -> Resultado<Self> {
        let aberto = unsafe {
            CertOpenStore(
                CERT_STORE_PROV_MEMORY,
                CERT_QUERY_ENCODING_TYPE(0),
                None,
                CERT_OPEN_STORE_FLAGS(0),
                None,
            )
        };
        Ok(Self(aberto.map_err(falha)?))
    }

    fn contextos(&self) -> Contextos<'_> {
        Contextos {
            repositorio: self,
            atual: std::ptr::null(),
        }
    }

    fn adicionar(&self, contexto: *const CERT_CONTEXT, se_existir: u32) -> Resultado<()> {
        unsafe { CertAddCertificateContextToStore(Some(self.0), contexto, se_existir, None) }
            .map_err(falha)
    }
}

impl Drop for Repositorio {
    fn drop(&mut self) {
        let _ = unsafe { CertCloseStore(Some(self.0), 0) };
    }
}

/// Percorre o repositório. Cada ponteiro só vale até o próximo passo.
struct Contextos<'a> {
    repositorio: &'a Repositorio,
    atual: *const CERT_CONTEXT,
}

impl Iterator for Contextos<'_> {
    type Item = *const CERT_CONTEXT;

    fn next(&mut self) -> Option<Self::Item> {
        let anterior = (!self.atual.is_null()).then_some(self.atual);
        // O Windows libera o anterior nesta chamada.
        self.atual = unsafe { CertEnumCertificatesInStore(self.repositorio.0, anterior) };
        (!self.atual.is_null()).then_some(self.atual)
    }
}

impl Drop for Contextos<'_> {
    fn drop(&mut self) {
        if !self.atual.is_null() {
            let _ = unsafe { CertFreeCertificateContext(Some(self.atual)) };
        }
    }
}

pub fn listar() -> Resultado<Vec<Certificado>> {
    let pessoal = Repositorio::pessoal()?;
    let mut lista: Vec<_> = pessoal
        .contextos()
        .filter(|&c| tem_chave(c))
        .filter_map(ler)
        .collect();
    lista.sort_by(|a, b| (&a.empresa, a.validade).cmp(&(&b.empresa, b.validade)));
    Ok(lista)
}

pub fn escolher() -> Resultado<Option<Certificado>> {
    let hoje = Local::now().date_naive();
    let pessoal = Repositorio::pessoal()?;
    // A janela mostra tudo o que está no repositório, então recebe um só com os que servem.
    let servem = Repositorio::em_memoria()?;
    for contexto in pessoal.contextos().filter(|&c| tem_chave(c)) {
        if ler(contexto).is_some_and(|c| c.validade_em(hoje) != Validade::Vencido) {
            servem.adicionar(contexto, CERT_STORE_ADD_ALWAYS)?;
        }
    }

    let escolhido = unsafe {
        CryptUIDlgSelectCertificateFromStore(
            servem.0,
            // A janela do programa, onde a pessoa acabou de clicar: a escolha fica na frente.
            Some(GetForegroundWindow()),
            w!("Escolher certificado"),
            w!("Selecione o certificado da empresa."),
            0,
            0,
            std::ptr::null(),
        )
    };
    if escolhido.is_null() {
        return Ok(None);
    }
    let certificado = ler(escolhido);
    let _ = unsafe { CertFreeCertificateContext(Some(escolhido)) };
    certificado.map(Some).ok_or(Erro::CertificadoInvalido)
}

pub fn conferir(arquivo: &Path, senha: &str) -> Resultado<Certificado> {
    com_senha(arquivo, senha, conferir_conteudo)
}

pub fn importar(arquivo: &Path, senha: &str) -> Resultado<Certificado> {
    com_senha(arquivo, senha, importar_conteudo)
}

fn com_senha(
    arquivo: &Path,
    senha: &str,
    usar: impl FnOnce(&mut [u8], &[u16]) -> Resultado<Certificado>,
) -> Resultado<Certificado> {
    let mut conteudo = std::fs::read(arquivo)?;
    let mut senha: Vec<u16> = senha.encode_utf16().chain([0]).collect();
    let resultado = usar(&mut conteudo, &senha);
    for letra in &mut senha {
        // Escrita que o compilador não pode descartar, para a senha sair da memória.
        unsafe { std::ptr::write_volatile(letra, 0) };
    }
    resultado
}

/// Abre sem gravar a chave: arquivo recusado não deixa rastro no Windows.
fn conferir_conteudo(conteudo: &mut [u8], senha: &[u16]) -> Resultado<Certificado> {
    let aberto = abrir_pfx(conteudo, senha, PKCS12_NO_PERSIST_KEY)?;
    let certificado = aberto
        .contextos()
        .find_map(ler)
        .ok_or(Erro::CertificadoInvalido)?;
    if certificado.validade_em(Local::now().date_naive()) == Validade::Vencido {
        return Err(Erro::CertificadoInvalido);
    }
    Ok(certificado)
}

fn importar_conteudo(conteudo: &mut [u8], senha: &[u16]) -> Resultado<Certificado> {
    let certificado = conferir_conteudo(conteudo, senha)?;

    // Sem CRYPT_EXPORTABLE, o Windows não deixa a chave sair depois. Não junte
    // PKCS12_ALLOW_OVERWRITE_KEY com PKCS12_PREFER_CNG_KSP: a importação dá certo, mas o
    // Windows perde o acesso à chave e a conexão falha com 12186.
    let aberto = abrir_pfx(conteudo, senha, CRYPT_USER_KEYSET | PKCS12_PREFER_CNG_KSP)?;
    let pessoal = Repositorio::pessoal()?;
    let intermediarios = Repositorio::do_usuario(w!("CA"))?;
    let mut instalado = false;
    for contexto in aberto.contextos() {
        if impressao_digital(contexto).as_ref() == Some(&certificado.impressao_digital) {
            if !tem_chave(contexto) {
                return Err(Erro::CertificadoInvalido);
            }
            pessoal.adicionar(contexto, CERT_STORE_ADD_REPLACE_EXISTING)?;
            instalado = true;
        } else if !tem_chave(contexto) {
            // A cadeia acompanha o certificado na conexão. Sem ela, o Windows ainda tenta achar.
            let _ = intermediarios.adicionar(contexto, CERT_STORE_ADD_USE_EXISTING);
        }
    }
    if instalado {
        Ok(certificado)
    } else {
        Err(Erro::CertificadoInvalido)
    }
}

fn abrir_pfx(
    conteudo: &mut [u8],
    senha: &[u16],
    opcoes: CRYPT_KEY_FLAGS,
) -> Resultado<Repositorio> {
    let dados = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(conteudo.len()).map_err(|_| Erro::CertificadoInvalido)?,
        pbData: conteudo.as_mut_ptr(),
    };
    match unsafe { PFXImportCertStore(&dados, PCWSTR(senha.as_ptr()), opcoes) } {
        Ok(repositorio) => Ok(Repositorio(repositorio)),
        Err(e) if e.code() == ERROR_INVALID_PASSWORD.to_hresult() => Err(Erro::SenhaIncorreta),
        Err(_) => Err(Erro::CertificadoInvalido),
    }
}

/// Entrega o certificado do Windows a `usar`, sem expor a chave.
pub(crate) fn com_certificado<T>(
    impressao: &[u8],
    usar: impl FnOnce(&CERT_CONTEXT) -> Resultado<T>,
) -> Resultado<T> {
    let pessoal = Repositorio::pessoal()?;
    let mut contextos = pessoal.contextos();
    let contexto = contextos
        .find(|&c| impressao_digital(c).as_deref() == Some(impressao))
        .ok_or(Erro::CertificadoInvalido)?;
    // `contextos` ainda segura o ponteiro enquanto `usar` roda.
    usar(unsafe { &*contexto })
}

/// `None` se não for certificado de empresa.
fn ler(contexto: *const CERT_CONTEXT) -> Option<Certificado> {
    let (der, vencimento) = unsafe {
        let c = &*contexto;
        (
            std::slice::from_raw_parts(c.pbCertEncoded, c.cbCertEncoded as usize),
            (*c.pCertInfo).NotAfter,
        )
    };
    let (empresa, cnpj) = identificar(&nome(contexto), der)?;
    Some(Certificado {
        empresa,
        cnpj,
        validade: data_local(vencimento)?,
        impressao_digital: impressao_digital(contexto)?,
    })
}

fn nome(contexto: *const CERT_CONTEXT) -> String {
    let tipo = CERT_NAME_SIMPLE_DISPLAY_TYPE;
    let tamanho = unsafe { CertGetNameStringW(contexto, tipo, 0, None, None) };
    let mut texto = vec![0u16; tamanho as usize];
    unsafe { CertGetNameStringW(contexto, tipo, 0, None, Some(&mut texto)) };
    String::from_utf16_lossy(&texto)
        .trim_end_matches('\0')
        .to_string()
}

fn tem_chave(contexto: *const CERT_CONTEXT) -> bool {
    propriedade(contexto, CERT_KEY_PROV_INFO_PROP_ID).is_some()
}

fn impressao_digital(contexto: *const CERT_CONTEXT) -> Option<Vec<u8>> {
    propriedade(contexto, CERT_SHA1_HASH_PROP_ID)
}

fn propriedade(contexto: *const CERT_CONTEXT, qual: u32) -> Option<Vec<u8>> {
    let mut tamanho = 0;
    unsafe { CertGetCertificateContextProperty(contexto, qual, None, &mut tamanho) }.ok()?;
    let mut dados = vec![0u8; tamanho as usize];
    let destino = dados.as_mut_ptr().cast::<c_void>();
    unsafe { CertGetCertificateContextProperty(contexto, qual, Some(destino), &mut tamanho) }
        .ok()?;
    dados.truncate(tamanho as usize);
    Some(dados)
}

/// O Windows conta em centenas de nanossegundos desde 1601.
fn data_local(momento: FILETIME) -> Option<NaiveDate> {
    const DE_1601_A_1970: i64 = 11_644_473_600;
    let total = (u64::from(momento.dwHighDateTime) << 32) | u64::from(momento.dwLowDateTime);
    let segundos = i64::try_from(total / 10_000_000).ok()? - DE_1601_A_1970;
    let utc = DateTime::<Utc>::from_timestamp(segundos, 0)?;
    Some(utc.with_timezone(&Local).date_naive())
}

fn falha(e: windows::core::Error) -> Erro {
    Erro::Arquivo(std::io::Error::from_raw_os_error(e.code().0))
}
