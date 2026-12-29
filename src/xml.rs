//! Leitura do XML da nota e dos eventos. Campos em `docs/REFERENCIA.md`.

use std::borrow::Cow;

use chrono::{Datelike, NaiveDate};
use roxmltree::{Document, Node};

use crate::erro::{Erro, Resultado};
use crate::modelo::{
    Centavos, Competencia, Documento, Nota, Pessoa, Situacao, Tipo, TributosFederais,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evento {
    pub chave_nota: String,
    /// `Normal` se o evento não muda a situação da nota.
    pub situacao: Situacao,
}

/// `situacao` sai sempre `Normal`: quem cancela ou substitui é o evento, que vem em outro XML.
pub fn ler_nota(xml: &[u8]) -> Resultado<Nota> {
    let texto = decodificar(xml);
    let documento = abrir(&texto)?;
    let raiz = documento.root();
    let nfse = descendente(raiz, "infNFSe").ok_or_else(|| falta("infNFSe"))?;
    let dps = descendente(nfse, "infDPS").ok_or_else(|| falta("infDPS"))?;

    let id = nfse.attribute("Id").unwrap_or_default();
    let chave = id.strip_prefix("NFS").unwrap_or(id);
    // A chave vira nome de arquivo, então só passa se tiver letras e números.
    if chave.is_empty() || !chave.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(falta("chave de acesso"));
    }

    let competencia = data(dps, "dCompet")?;
    let valores_dps = filho(dps, "valores").ok_or_else(|| falta("valores"))?;
    let valores_nfse = filho(nfse, "valores");
    let da_nfse = |nome| valores_nfse.and_then(|v| valor(v, nome));
    let federais = descendente(valores_dps, "tribFed");
    let dos_federais = |nome| federais.and_then(|t| valor(t, nome));

    Ok(Nota {
        chave: chave.to_string(),
        numero: texto_de(nfse, "nNFSe").ok_or_else(|| falta("nNFSe"))?,
        emissao: data(dps, "dhEmi")?,
        dia_da_competencia: competencia,
        competencia: Competencia {
            ano: competencia.year(),
            mes: competencia.month(),
        },
        prestador: prestador(nfse, dps).ok_or_else(|| falta("prestador"))?,
        tomador: filho(dps, "toma").map(pessoa),
        intermediario: filho(dps, "interm").map(pessoa),
        descricao: ["xDescServ", "xInfComp"]
            .into_iter()
            .filter_map(|nome| texto_de(dps, nome))
            .collect::<Vec<_>>()
            .join("\n"),
        valor_servico: valor(valores_dps, "vServ").ok_or_else(|| falta("vServ"))?,
        valor_iss: da_nfse("vISSQN"),
        iss_retido: matches!(
            texto_de(valores_dps, "tpRetISSQN").as_deref(),
            Some("2" | "3")
        ),
        federais: TributosFederais {
            ret_irrf: dos_federais("vRetIRRF"),
            ret_cp: dos_federais("vRetCP"),
            ret_csll: dos_federais("vRetCSLL"),
            pis: dos_federais("vPis"),
            cofins: dos_federais("vCofins"),
            codigo_retencao: federais
                .and_then(|t| texto_de(t, "tpRetPisCofins"))
                .and_then(|t| t.parse().ok()),
        },
        total_retido: da_nfse("vTotalRet"),
        valor_liquido: da_nfse("vLiq"),
        situacao: Situacao::Normal,
    })
}

pub fn ler_evento(xml: &[u8]) -> Resultado<Evento> {
    let texto = decodificar(xml);
    let documento = abrir(&texto)?;
    let raiz = documento.root();
    let tem = |nome| descendente(raiz, nome).is_some();
    Ok(Evento {
        chave_nota: texto_de(raiz, "chNFSe").ok_or_else(|| falta("chNFSe"))?,
        situacao: if tem("e105102") {
            Situacao::Substituida
        } else if ["e101101", "e105104", "e305101"].into_iter().any(tem) {
            Situacao::Cancelada
        } else {
            Situacao::Normal
        },
    })
}

/// `None` se a empresa não aparecer na nota.
pub fn tipo_para(nota: &Nota, empresa: &Documento) -> Option<Tipo> {
    let empresa = empresa.normalizado();
    let e_ela = |pessoa: &Pessoa| pessoa.documento.normalizado() == empresa;
    if empresa.is_empty() {
        None
    } else if e_ela(&nota.prestador) {
        Some(Tipo::Prestada)
    } else if nota.tomador.as_ref().is_some_and(e_ela) {
        Some(Tipo::Tomada)
    } else if nota.intermediario.as_ref().is_some_and(e_ela) {
        Some(Tipo::Intermediada)
    } else {
        None
    }
}

/// Quem aparece na nota e é outro estabelecimento da empresa: a filial, para quem consulta
/// pela matriz.
pub fn outros_estabelecimentos(nota: &Nota, empresa: &Documento) -> Vec<Pessoa> {
    let mut achados: Vec<Pessoa> = Vec::new();
    let pessoas = [
        Some(&nota.prestador),
        nota.tomador.as_ref(),
        nota.intermediario.as_ref(),
    ];
    for pessoa in pessoas.into_iter().flatten() {
        let repetida = achados
            .iter()
            .any(|p| p.documento.normalizado() == pessoa.documento.normalizado());
        if !repetida && pessoa.documento.e_outro_estabelecimento_de(empresa) {
            achados.push(pessoa.clone());
        }
    }
    achados
}

/// O padrão é UTF-8. Se não for, trata como Latin-1, em que cada byte é um caractere.
pub(crate) fn decodificar(xml: &[u8]) -> Cow<'_, str> {
    let xml = xml.strip_prefix(b"\xef\xbb\xbf").unwrap_or(xml);
    match std::str::from_utf8(xml) {
        Ok(texto) => Cow::Borrowed(texto),
        Err(_) => Cow::Owned(xml.iter().map(|&b| char::from(b)).collect()),
    }
}

pub(crate) fn abrir(texto: &str) -> Resultado<Document<'_>> {
    Document::parse(texto).map_err(|_| Erro::XmlInvalido("o arquivo está malformado".into()))
}

pub(crate) fn falta(campo: &str) -> Erro {
    Erro::XmlInvalido(format!("falta o campo {campo}"))
}

pub(crate) fn filho<'a, 'i>(no: Node<'a, 'i>, nome: &str) -> Option<Node<'a, 'i>> {
    no.children().find(|n| n.tag_name().name() == nome)
}

pub(crate) fn descendente<'a, 'i>(no: Node<'a, 'i>, nome: &str) -> Option<Node<'a, 'i>> {
    no.descendants().find(|n| n.tag_name().name() == nome)
}

/// Texto do primeiro campo com esse nome, em qualquer nível. Campo vazio conta como ausente.
fn texto_de(no: Node<'_, '_>, nome: &str) -> Option<String> {
    let texto = descendente(no, nome)?.text()?.trim();
    (!texto.is_empty()).then(|| texto.to_string())
}

fn valor(no: Node<'_, '_>, nome: &str) -> Option<Centavos> {
    Centavos::do_xml(&texto_de(no, nome)?)
}

/// Aceita data (`2026-11-10`) ou data e hora (`2026-11-10T09:00:00-03:00`).
fn data(no: Node<'_, '_>, nome: &str) -> Resultado<NaiveDate> {
    texto_de(no, nome)
        .and_then(|t| NaiveDate::parse_from_str(t.get(..10)?, "%Y-%m-%d").ok())
        .ok_or_else(|| falta(nome))
}

/// Quase sempre o prestador é o emitente, e só o grupo `emit` traz o nome dele. Quando a nota
/// foi emitida pelo tomador ou pelo intermediário (`tpEmit` 2 ou 3), vale o grupo `prest`.
fn prestador(nfse: Node<'_, '_>, dps: Node<'_, '_>) -> Option<Pessoa> {
    let emitente = filho(nfse, "emit").map(pessoa);
    let declarado = filho(dps, "prest").map(pessoa);
    if emitido_pelo_prestador(dps) {
        emitente.or(declarado)
    } else {
        declarado.or(emitente)
    }
}

pub(crate) fn emitido_pelo_prestador(dps: Node<'_, '_>) -> bool {
    !matches!(texto_de(dps, "tpEmit").as_deref(), Some("2" | "3"))
}

/// Só olha os filhos diretos, porque o endereço e outros grupos têm campos parecidos.
fn pessoa(no: Node<'_, '_>) -> Pessoa {
    let campo = |nome| {
        filho(no, nome)
            .and_then(|n| n.text())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    };
    Pessoa {
        // NIF é o documento de quem é do exterior.
        documento: Documento(
            ["CNPJ", "CPF", "NIF"]
                .into_iter()
                .find_map(campo)
                .unwrap_or_default(),
        ),
        nome: campo("xNome").unwrap_or_default(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const NOTA: &[u8] = include_bytes!("../tests/exemplos/nota.xml");
    const CANCELAMENTO: &[u8] = include_bytes!("../tests/exemplos/cancelamento.xml");

    #[test]
    fn le_todos_os_campos_da_nota() {
        let nota = ler_nota(NOTA).unwrap();
        assert_eq!(nota.chave.len(), 50);
        assert_eq!(nota.numero, "512");
        assert_eq!(nota.emissao, NaiveDate::from_ymd_opt(2026, 12, 2).unwrap());
        let competencia = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        assert_eq!(nota.dia_da_competencia, competencia);
        assert_eq!(nota.competencia.to_string(), "2026-11");
        assert_eq!(nota.prestador.nome, "Contábil Amostra S/S");
        assert_eq!(nota.prestador.documento.0, "99999006000100");
        assert_eq!(nota.tomador.unwrap().documento.0, "99999001000100");
        assert_eq!(nota.intermediario, None);
        assert_eq!(
            nota.descricao,
            "Honorários contábeis de novembro\nVencimento dia 10"
        );
        assert_eq!(nota.valor_servico, Centavos(145_000));
        assert_eq!(nota.valor_iss, Some(Centavos(2_900)));
        assert!(!nota.iss_retido);
        assert_eq!(nota.federais.ret_irrf, Some(Centavos(2_175)));
        assert_eq!(nota.federais.ret_cp, None);
        assert_eq!(nota.federais.ret_csll, Some(Centavos(6_743)));
        assert_eq!(nota.federais.codigo_retencao, Some(3));
        assert_eq!(nota.total_retido, Some(Centavos(8_918)));
        assert_eq!(nota.valor_liquido, Some(Centavos(136_082)));
    }

    #[test]
    fn nota_emitida_pelo_tomador_tem_o_prestador_certo() {
        let xml = String::from_utf8_lossy(NOTA)
            .replace("<tpEmit>1</tpEmit>", "<tpEmit>2</tpEmit>")
            .replacen(
                "<CNPJ>99999006000100</CNPJ>",
                "<CNPJ>99999001000100</CNPJ>",
                1,
            );
        let nota = ler_nota(xml.as_bytes()).unwrap();
        assert_eq!(nota.prestador.documento.0, "99999006000100");
        let padaria = Documento("99999001000100".into());
        assert_eq!(tipo_para(&nota, &padaria), Some(Tipo::Tomada));
    }

    #[test]
    fn le_eventos() {
        let evento = ler_evento(CANCELAMENTO).unwrap();
        assert_eq!(evento.chave_nota, ler_nota(NOTA).unwrap().chave);
        assert_eq!(evento.situacao, Situacao::Cancelada);

        let com = |codigo: &str| {
            let xml = String::from_utf8_lossy(CANCELAMENTO).replace("e101101", codigo);
            ler_evento(xml.as_bytes()).unwrap().situacao
        };
        assert_eq!(com("e105102"), Situacao::Substituida);
        assert_eq!(com("e202201"), Situacao::Normal);
    }

    #[test]
    fn xml_ruim_da_erro_sem_derrubar() {
        for ruim in ["", "texto", "<NFSe>", "<NFSe/>", "<infNFSe Id='NFS../x'/>"] {
            assert!(matches!(
                ler_nota(ruim.as_bytes()),
                Err(Erro::XmlInvalido(_))
            ));
        }
    }

    #[test]
    fn le_xml_em_latin1() {
        let texto = String::from_utf8_lossy(NOTA).replace("UTF-8", "ISO-8859-1");
        let latin1: Vec<u8> = texto.chars().map(|c| c as u8).collect();
        assert_eq!(
            ler_nota(&latin1).unwrap().prestador.nome,
            "Contábil Amostra S/S"
        );
    }
}
