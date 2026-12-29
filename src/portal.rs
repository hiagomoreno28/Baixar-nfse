//! Consulta à API do Portal Nacional. Detalhes em `docs/REFERENCIA.md`.

#[cfg(windows)]
mod winhttp;

use std::io::Read;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::certificado::Certificado;
use crate::erro::{Erro, Resultado};
use crate::modelo::Documento;

pub const PRODUCAO: &str = "https://adn.nfse.gov.br";
pub const PRODUCAO_RESTRITA: &str = "https://adn.producaorestrita.nfse.gov.br";

/// Uma nota tem alguns KB. O limite protege de um arquivo compactado malformado.
const TAMANHO_MAXIMO_XML: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TipoDocumento {
    Nota,
    Evento(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentoBaixado {
    pub nsu: u64,
    pub chave: String,
    pub tipo: TipoDocumento,
    pub xml: Vec<u8>,
}

/// Permite testar o download sem rede nem certificado.
pub trait Portal {
    /// Pausa entre uma consulta e a seguinte.
    fn intervalo(&self) -> Duration {
        Duration::from_millis(1500)
    }

    /// Busca um lote a partir do NSU. Lista vazia significa que não há documento novo.
    /// Faz uma tentativa só: quem repete é o `baixador`, que pode ser parado durante a espera.
    fn consultar(&self, cnpj: &Documento, nsu: u64) -> Resultado<Vec<DocumentoBaixado>>;
}

pub struct PortalNacional {
    pub endereco: &'static str,
    pub certificado: Certificado,
}

impl Portal for PortalNacional {
    #[cfg(windows)]
    fn consultar(&self, cnpj: &Documento, nsu: u64) -> Resultado<Vec<DocumentoBaixado>> {
        let resposta = winhttp::buscar(self.endereco, &caminho(cnpj, nsu), &self.certificado)?;
        interpretar(&resposta)
    }

    #[cfg(not(windows))]
    fn consultar(&self, _cnpj: &Documento, _nsu: u64) -> Resultado<Vec<DocumentoBaixado>> {
        Err(Erro::SoNoWindows)
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
struct Resposta {
    status: u32,
    esperar: Option<Duration>,
    corpo: Vec<u8>,
}

#[cfg_attr(not(windows), allow(dead_code))]
fn caminho(cnpj: &Documento, nsu: u64) -> String {
    let cnpj = cnpj.normalizado();
    format!("/contribuintes/DFe/{nsu}?lote=true&cnpjConsulta={cnpj}")
}

#[cfg_attr(not(windows), allow(dead_code))]
fn interpretar(resposta: &Resposta) -> Resultado<Vec<DocumentoBaixado>> {
    let corpo = String::from_utf8_lossy(&resposta.corpo);
    let corpo = corpo.trim_start_matches('\u{feff}');
    match resposta.status {
        200..=299 => ler_resposta(corpo),
        429 | 500..=599 => Err(Erro::PortalPediuPausa(resposta.esperar)),
        status => {
            // Mesmo em erro, o Portal costuma explicar o motivo no JSON.
            if let Ok(json) = serde_json::from_str::<Value>(corpo)
                && let Some(erro) = erro_da_resposta(&json)
            {
                return erro.map_or(Ok(vec![]), Err);
            }
            match status {
                404 => Ok(vec![]),
                401 | 403 => Err(Erro::CertificadoInvalido),
                _ => Err(Erro::Portal {
                    codigo: format!("HTTP {status}"),
                    mensagem: "resposta inesperada".into(),
                }),
            }
        }
    }
}

/// Separa os documentos do JSON, já com base64 e gzip desfeitos.
pub fn ler_resposta(json: &str) -> Resultado<Vec<DocumentoBaixado>> {
    let json: Value =
        serde_json::from_str(json).map_err(|_| inesperada("a resposta não é um JSON"))?;
    let lote = match campo(&json, "LoteDFe") {
        Some(Value::Array(lote)) => lote.as_slice(),
        _ => &[],
    };
    if lote.is_empty() {
        return match erro_da_resposta(&json) {
            Some(Some(erro)) => Err(erro),
            Some(None) => Ok(vec![]),
            // Só aceita "não há nota" de uma resposta que tenha a cara da API.
            None if campo(&json, "LoteDFe").is_some()
                || campo(&json, "StatusProcessamento").is_some() =>
            {
                Ok(vec![])
            }
            None => Err(inesperada("a resposta não tem os campos esperados")),
        };
    }
    lote.iter().map(ler_documento).collect()
}

fn ler_documento(item: &Value) -> Resultado<DocumentoBaixado> {
    let nsu = match campo(item, "NSU") {
        Some(Value::Number(n)) => n.as_u64(),
        Some(Value::String(s)) => s.trim().parse().ok(),
        _ => None,
    }
    .ok_or_else(|| inesperada("documento sem NSU"))?;
    let tipo = texto(item, "TipoDocumento").to_uppercase();
    let conteudo = texto(item, "ArquivoXml");
    if conteudo.is_empty() {
        return Err(inesperada(&format!("documento {nsu} sem XML")));
    }
    Ok(DocumentoBaixado {
        nsu,
        chave: texto(item, "ChaveAcesso").to_string(),
        tipo: if tipo.contains("EVENTO") {
            TipoDocumento::Evento(texto(item, "TipoEvento").to_string())
        } else {
            TipoDocumento::Nota
        },
        xml: abrir_xml(conteudo)
            .ok_or_else(|| inesperada(&format!("não foi possível abrir o documento {nsu}")))?,
    })
}

fn abrir_xml(base64: &str) -> Option<Vec<u8>> {
    let limpo: String = base64.split_whitespace().collect();
    let dados = STANDARD.decode(limpo).ok()?;
    if !dados.starts_with(&[0x1f, 0x8b]) {
        return Some(dados);
    }
    let mut xml = Vec::new();
    flate2::read::MultiGzDecoder::new(dados.as_slice())
        .take(TAMANHO_MAXIMO_XML + 1)
        .read_to_end(&mut xml)
        .ok()?;
    (xml.len() as u64 <= TAMANHO_MAXIMO_XML).then_some(xml)
}

/// `None`: a resposta não traz erro. `Some(None)`: não há documento novo (E2220).
fn erro_da_resposta(json: &Value) -> Option<Option<Erro>> {
    if let Some(Value::Array(erros)) = campo(json, "Erros")
        && let Some(primeiro) = erros.first()
    {
        let codigo = texto(primeiro, "Codigo").trim().to_uppercase();
        return Some(match codigo.as_str() {
            "E2220" => None,
            "E2210" | "E2211" | "E2212" | "E2213" => Some(Erro::CertificadoInvalido),
            "E2245" => Some(Erro::SemProcuracao),
            _ => Some(Erro::Portal {
                codigo,
                mensagem: texto(primeiro, "Descricao").to_string(),
            }),
        });
    }
    let status = texto(json, "StatusProcessamento").to_uppercase();
    status.contains("REJEI").then(|| {
        Some(Erro::Portal {
            codigo: status,
            mensagem: "consulta rejeitada sem explicação".into(),
        })
    })
}

/// A API já variou entre `PascalCase` e `camelCase`.
fn campo<'a>(objeto: &'a Value, nome: &str) -> Option<&'a Value> {
    objeto
        .as_object()?
        .iter()
        .find(|(chave, _)| chave.eq_ignore_ascii_case(nome))
        .map(|(_, valor)| valor)
}

fn texto<'a>(objeto: &'a Value, nome: &str) -> &'a str {
    campo(objeto, nome)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn inesperada(motivo: &str) -> Erro {
    Erro::Portal {
        codigo: "resposta inesperada".into(),
        mensagem: motivo.into(),
    }
}

#[cfg(test)]
mod testes {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    fn compactado(xml: &str) -> String {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
        gzip.write_all(xml.as_bytes()).unwrap();
        STANDARD.encode(gzip.finish().unwrap())
    }

    fn resposta(status: u32, corpo: &str) -> Resultado<Vec<DocumentoBaixado>> {
        interpretar(&Resposta {
            status,
            esperar: Some(Duration::from_secs(7)),
            corpo: corpo.as_bytes().to_vec(),
        })
    }

    #[test]
    fn le_lote_em_pascal_case_com_gzip() {
        let json = format!(
            r#"{{"StatusProcessamento":"DOCUMENTOS_LOCALIZADOS","LoteDFe":[
                {{"NSU":5,"ChaveAcesso":"123","TipoDocumento":"NFSE","ArquivoXml":"{}"}}]}}"#,
            compactado("<NFSe/>")
        );
        assert_eq!(
            ler_resposta(&json).unwrap(),
            [DocumentoBaixado {
                nsu: 5,
                chave: "123".into(),
                tipo: TipoDocumento::Nota,
                xml: b"<NFSe/>".to_vec(),
            }]
        );
    }

    #[test]
    fn le_lote_em_camel_case_sem_gzip() {
        let json = format!(
            r#"{{"loteDFe":[{{"nsu":"6","chaveAcesso":"123","tipoDocumento":"EVENTO",
                "tipoEvento":"CANCELAMENTO","arquivoXml":"{}"}}]}}"#,
            STANDARD.encode("<evento/>")
        );
        let lote = ler_resposta(&json).unwrap();
        assert_eq!(lote[0].nsu, 6);
        assert_eq!(lote[0].tipo, TipoDocumento::Evento("CANCELAMENTO".into()));
        assert_eq!(lote[0].xml, b"<evento/>");
    }

    #[test]
    fn sem_documento_novo_devolve_lista_vazia() {
        let e2220 = r#"{"StatusProcessamento":"NENHUM_DOCUMENTO_LOCALIZADO","LoteDFe":null,
            "Erros":[{"Codigo":"E2220","Descricao":"Nenhum documento localizado"}]}"#;
        assert!(resposta(404, e2220).unwrap().is_empty());
        assert!(resposta(200, e2220).unwrap().is_empty());
        assert!(resposta(404, "").unwrap().is_empty());
        assert!(resposta(200, r#"{"LoteDFe":[]}"#).unwrap().is_empty());
    }

    #[test]
    fn traduz_os_erros_do_portal() {
        let com = |codigo: &str| {
            let json = format!(r#"{{"erros":[{{"codigo":"{codigo}","descricao":"motivo"}}]}}"#);
            resposta(400, &json).unwrap_err()
        };
        assert!(matches!(com("E2212"), Erro::CertificadoInvalido));
        assert!(matches!(com("E2245"), Erro::SemProcuracao));
        assert!(matches!(com("E9999"), Erro::Portal { codigo, .. } if codigo == "E9999"));
        assert!(matches!(
            resposta(403, "<html>"),
            Err(Erro::CertificadoInvalido)
        ));
        assert!(matches!(
            resposta(503, "<html>"),
            Err(Erro::PortalPediuPausa(Some(d))) if d.as_secs() == 7
        ));
    }

    /// Uma página de aviso com status 200 não pode ser tomada por "nenhuma nota".
    #[test]
    fn resposta_estranha_e_erro() {
        assert!(resposta(200, "<html>manutenção</html>").is_err());
        assert!(resposta(200, "{}").is_err());
        assert!(resposta(200, r#"{"LoteDFe":[{"NSU":1,"ArquivoXml":"???"}]}"#).is_err());
        assert!(resposta(200, r#"{"StatusProcessamento":"REJEICAO"}"#).is_err());
    }

    #[test]
    fn monta_o_endereco() {
        assert_eq!(
            caminho(&Documento("99.999.001/0001-00".into()), 51),
            "/contribuintes/DFe/51?lote=true&cnpjConsulta=99999001000100"
        );
    }
}
