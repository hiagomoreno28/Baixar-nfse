//! Preferências da pessoa, salvas no perfil do Windows dela.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::erro::{Erro, Resultado};
use crate::modelo::{Competencia, Documento};
use crate::pastas::gravar;
use crate::tema::Aparencia;

const ULTIMOS: usize = 10;
/// Depois disso procura de novo, porque a empresa pode ter aberto filial.
const DIAS_ENTRE_PROCURAS: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// `None` na primeira vez: abre a tela de configuração inicial.
    pub pasta_principal: Option<PathBuf>,
    pub aparencia: Aparencia,
    /// CNPJs de filiais que o programa achou ou a pessoa cadastrou. Usam o certificado da mesma empresa.
    pub filiais: BTreeSet<String>,
    /// Dia da última procura de filiais no Portal, pelos 8 primeiros caracteres do CNPJ.
    pub procuras: BTreeMap<String, String>,
    /// Quantas filiais a pessoa disse que a empresa tem, pelos 8 primeiros caracteres do CNPJ.
    pub quantas_filiais: BTreeMap<String, u32>,
    /// O mais recente primeiro.
    pub ultimos: Vec<UltimoDownload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UltimoDownload {
    pub empresa: String,
    pub cnpj: String,
    pub competencia: Competencia,
    pub notas: usize,
    pub avisos: usize,
    /// Hora local, no formato `2026-12-22T09:12:00`.
    #[serde(with = "hora_local")]
    pub quando: NaiveDateTime,
}

/// `%APPDATA%\baixar-nfse\config.json`. Fora do Windows, só para desenvolver.
pub fn caminho() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("HOME").map(|casa| Path::new(&casa).join(".config"))
    };
    base.unwrap_or_else(|| PathBuf::from("."))
        .join("baixar-nfse")
        .join("config.json")
}

impl Config {
    /// Sem arquivo, devolve o padrão.
    pub fn carregar(arquivo: &Path) -> Resultado<Self> {
        match fs::read(arquivo) {
            Ok(json) => serde_json::from_slice(&json)
                .map_err(|e| Erro::Arquivo(std::io::Error::new(ErrorKind::InvalidData, e))),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn salvar(&self, arquivo: &Path) -> Resultado<()> {
        let json =
            serde_json::to_vec_pretty(self).map_err(|e| Erro::Arquivo(std::io::Error::other(e)))?;
        gravar(arquivo, &json)
    }

    /// Falso também para quem não tem CNPJ. Quem disse quantas são só procura uma vez.
    pub fn falta_procurar_filiais(&self, cnpj: &Documento, hoje: NaiveDate) -> bool {
        let Some(raiz) = cnpj.raiz() else {
            return false;
        };
        let ultima = self.procuras.get(&raiz).and_then(|dia| dia.parse().ok());
        ultima.is_none_or(|dia: NaiveDate| {
            self.quantas_filiais(cnpj).is_none()
                && !(0..DIAS_ENTRE_PROCURAS).contains(&(hoje - dia).num_days())
        })
    }

    /// Quantas filiais a pessoa disse que a empresa tem.
    pub fn quantas_filiais(&self, cnpj: &Documento) -> Option<u32> {
        self.quantas_filiais.get(&cnpj.raiz()?).copied()
    }

    /// Falta procurar e falta perguntar quantas são.
    pub fn falta_perguntar(&self, cnpj: &Documento) -> bool {
        cnpj.raiz().is_some_and(|raiz| {
            !self.procuras.contains_key(&raiz) && !self.quantas_filiais.contains_key(&raiz)
        })
    }

    pub fn procurou_filiais(&mut self, cnpj: &Documento, hoje: NaiveDate) {
        if let Some(raiz) = cnpj.raiz() {
            self.procuras.insert(raiz, hoje.to_string());
        }
    }

    /// Repetir a mesma empresa e o mesmo mês atualiza a linha, em vez de criar outra.
    pub fn anotar(&mut self, novo: UltimoDownload) {
        self.ultimos
            .retain(|u| u.cnpj != novo.cnpj || u.competencia != novo.competencia);
        self.ultimos.insert(0, novo);
        self.ultimos.truncate(ULTIMOS);
    }
}

mod hora_local {
    use chrono::NaiveDateTime;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    const FORMATO: &str = "%Y-%m-%dT%H:%M:%S";

    pub fn serialize<S: Serializer>(quando: &NaiveDateTime, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&quando.format(FORMATO))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<NaiveDateTime, D::Error> {
        NaiveDateTime::parse_from_str(&String::deserialize(d)?, FORMATO).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::NaiveDate;

    fn ultimo(cnpj: usize, notas: usize) -> UltimoDownload {
        UltimoDownload {
            empresa: "Padaria Modelo Ltda".into(),
            cnpj: cnpj.to_string(),
            competencia: Competencia { ano: 2026, mes: 11 },
            notas,
            avisos: 0,
            quando: NaiveDate::from_ymd_opt(2026, 12, 22)
                .and_then(|d| d.and_hms_opt(9, 12, 0))
                .unwrap(),
        }
    }

    #[test]
    fn salva_e_carrega() {
        let pasta = tempfile::tempdir().unwrap();
        let arquivo = pasta.path().join("nova").join("config.json");
        assert_eq!(Config::carregar(&arquivo).unwrap(), Config::default());
        let mut config = Config {
            pasta_principal: Some("C:\\NFS-e".into()),
            aparencia: Aparencia::Claro,
            ..Default::default()
        };
        config.anotar(ultimo(1, 3));
        config.salvar(&arquivo).unwrap();
        assert_eq!(Config::carregar(&arquivo).unwrap(), config);
        fs::write(&arquivo, "{").unwrap();
        assert!(Config::carregar(&arquivo).is_err());
    }

    #[test]
    fn procura_filiais_uma_vez_por_mes() {
        let matriz = Documento("99999001000159".into());
        let filial = Documento("99999001000230".into());
        let dia = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let mut config = Config::default();
        assert!(config.falta_procurar_filiais(&matriz, dia(1)));
        assert!(config.falta_perguntar(&matriz));
        config.procurou_filiais(&matriz, dia(1));
        assert!(!config.falta_perguntar(&filial));
        assert!(!config.falta_procurar_filiais(&filial, dia(30)));
        assert!(config.falta_procurar_filiais(&matriz, dia(31)));
        config.quantas_filiais.insert("99999001".into(), 3);
        assert!(!config.falta_procurar_filiais(&matriz, dia(31)));
        assert!(!config.falta_procurar_filiais(&Documento("12345678909".into()), dia(1)));
    }

    #[test]
    fn ultimos_nao_repetem_e_tem_limite() {
        let mut config = Config::default();
        for cnpj in 0..ULTIMOS + 2 {
            config.anotar(ultimo(cnpj, 1));
        }
        config.anotar(ultimo(5, 9));
        assert_eq!(config.ultimos.len(), ULTIMOS);
        assert_eq!(config.ultimos[0], ultimo(5, 9));
        assert_eq!(config.ultimos.iter().filter(|u| u.cnpj == "5").count(), 1);
    }
}
