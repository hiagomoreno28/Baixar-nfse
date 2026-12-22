//! Conexão pelo WinHTTP, que usa o certificado do Windows sem extrair a chave.

use std::ffi::c_void;
use std::time::Duration;

use windows::Win32::Foundation::GetLastError;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::CERT_CONTEXT;
use windows::core::{HRESULT, PCWSTR, w};

use super::Resposta;
use crate::certificado::{Certificado, com_certificado};
use crate::erro::{Erro, Resultado};

/// Em milissegundos: achar o endereço, conectar, enviar e receber.
const PRAZOS: [i32; 4] = [15_000, 15_000, 30_000, 60_000];

/// Fecha a conexão ao sair de uso.
struct Conexao(*mut c_void);

impl Conexao {
    fn nova(ponteiro: *mut c_void) -> Resultado<Self> {
        if ponteiro.is_null() {
            return Err(traduzir(unsafe { GetLastError() }.to_hresult()));
        }
        Ok(Self(ponteiro))
    }
}

impl Drop for Conexao {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

pub(super) fn buscar(
    endereco: &str,
    caminho: &str,
    certificado: &Certificado,
) -> Resultado<Resposta> {
    com_certificado(&certificado.impressao_digital, |contexto| {
        requisitar(endereco, caminho, contexto)
    })
}

fn requisitar(endereco: &str, caminho: &str, certificado: &CERT_CONTEXT) -> Resultado<Resposta> {
    let servidor = endereco.trim_start_matches("https://");
    let (servidor, porta) = match servidor.split_once(':') {
        Some((nome, porta)) => (nome, porta.parse().map_err(|_| Erro::PortalForaDoAr)?),
        None => (servidor, 443),
    };
    let servidor = texto_do_windows(servidor);
    let caminho = texto_do_windows(caminho);
    let cabecalhos: Vec<u16> = "Accept: application/json".encode_utf16().collect();

    // Uma conexão é fechada antes da que ela usa, porque o descarte segue a ordem inversa.
    let sessao = Conexao::nova(unsafe {
        WinHttpOpen(
            w!("baixar-nfse"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    })?;
    let [achar, conectar, enviar, receber] = PRAZOS;
    unsafe { WinHttpSetTimeouts(sessao.0, achar, conectar, enviar, receber) }.map_err(falha)?;
    let conexao =
        Conexao::nova(unsafe { WinHttpConnect(sessao.0, PCWSTR(servidor.as_ptr()), porta, 0) })?;
    let pedido = Conexao::nova(unsafe {
        WinHttpOpenRequest(
            conexao.0,
            w!("GET"),
            PCWSTR(caminho.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    })?;

    let bytes_do_certificado = unsafe {
        std::slice::from_raw_parts(
            std::ptr::from_ref(certificado).cast::<u8>(),
            size_of::<CERT_CONTEXT>(),
        )
    };
    unsafe {
        WinHttpSetOption(
            Some(pedido.0),
            WINHTTP_OPTION_CLIENT_CERT_CONTEXT,
            Some(bytes_do_certificado),
        )
        .map_err(falha)?;
        WinHttpSendRequest(pedido.0, Some(&cabecalhos), None, 0, 0, 0).map_err(falha)?;
        WinHttpReceiveResponse(pedido.0, std::ptr::null_mut()).map_err(falha)?;
    }

    Ok(Resposta {
        status: numero(&pedido, WINHTTP_QUERY_STATUS_CODE).ok_or(Erro::PortalForaDoAr)?,
        // O Portal também pode mandar uma data; nesse caso vale a espera padrão.
        esperar: numero(&pedido, WINHTTP_QUERY_RETRY_AFTER)
            .map(|s| Duration::from_secs(u64::from(s))),
        corpo: ler_corpo(&pedido)?,
    })
}

/// Lê o cabeçalho como texto, porque o Windows só converte alguns deles em número.
fn numero(pedido: &Conexao, cabecalho: u32) -> Option<u32> {
    let mut texto = [0u16; 64];
    let mut tamanho = size_of_val(&texto) as u32;
    unsafe {
        WinHttpQueryHeaders(
            pedido.0,
            cabecalho,
            PCWSTR::null(),
            Some(texto.as_mut_ptr().cast()),
            &mut tamanho,
            std::ptr::null_mut(),
        )
    }
    .ok()?;
    let lido = String::from_utf16_lossy(texto.get(..tamanho as usize / 2)?);
    lido.trim().parse().ok()
}

fn ler_corpo(pedido: &Conexao) -> Resultado<Vec<u8>> {
    let mut corpo = Vec::new();
    let mut parte = vec![0u8; 64 * 1024];
    loop {
        let mut lidos = 0;
        unsafe {
            WinHttpReadData(
                pedido.0,
                parte.as_mut_ptr().cast(),
                parte.len() as u32,
                &mut lidos,
            )
        }
        .map_err(falha)?;
        if lidos == 0 {
            return Ok(corpo);
        }
        corpo.extend_from_slice(&parte[..lidos as usize]);
    }
}

fn falha(e: windows::core::Error) -> Erro {
    traduzir(e.code())
}

fn traduzir(codigo: HRESULT) -> Erro {
    // O código do WinHTTP ocupa os 16 bits finais.
    match codigo.0 as u32 & 0xffff {
        ERROR_WINHTTP_CLIENT_AUTH_CERT_NEEDED
        | ERROR_WINHTTP_CLIENT_CERT_NO_PRIVATE_KEY
        | ERROR_WINHTTP_CLIENT_CERT_NO_ACCESS_PRIVATE_KEY => Erro::CertificadoInvalido,
        ERROR_WINHTTP_SECURE_FAILURE => Erro::Portal {
            codigo: "conexão segura".into(),
            mensagem: "o Windows não reconheceu o certificado do site do Portal".into(),
        },
        outro => Erro::SemConexao(outro),
    }
}

fn texto_do_windows(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain([0]).collect()
}
