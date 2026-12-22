//! Descrições dos códigos do leiaute oficial (Anexo I, versões 1.01 e 1.02, e Anexo VI) e
//! nomes dos municípios (Anexo A). Código desconhecido devolve `None` e sai como veio.

/// Uma linha por município: código do IBGE, espaço e nome, em ordem de código.
static MUNICIPIOS: &str = include_str!("dados/municipios.txt");

pub fn municipio(codigo: &str) -> Option<&'static str> {
    MUNICIPIOS
        .lines()
        .filter_map(|linha| linha.split_once(' '))
        .find(|(c, _)| *c == codigo)
        .map(|(_, nome)| nome)
}

/// Os dois primeiros dígitos do código do IBGE dizem o estado.
pub fn uf(codigo: &str) -> Option<&'static str> {
    Some(match codigo.get(..2)? {
        "11" => "RO",
        "12" => "AC",
        "13" => "AM",
        "14" => "RR",
        "15" => "PA",
        "16" => "AP",
        "17" => "TO",
        "21" => "MA",
        "22" => "PI",
        "23" => "CE",
        "24" => "RN",
        "25" => "PB",
        "26" => "PE",
        "27" => "AL",
        "28" => "SE",
        "29" => "BA",
        "31" => "MG",
        "32" => "ES",
        "33" => "RJ",
        "35" => "SP",
        "41" => "PR",
        "42" => "SC",
        "43" => "RS",
        "50" => "MS",
        "51" => "MT",
        "52" => "GO",
        "53" => "DF",
        _ => return None,
    })
}

pub fn descricao(campo: &str, codigo: &str) -> Option<&'static str> {
    Some(match (campo, codigo) {
        ("ambGer", "1") => "Sistema Próprio do Município",
        ("ambGer", "2") => "Sefin Nacional NFS-e",
        ("tpAmb", "1") => "Produção",
        ("tpAmb", "2") => "Homologação",
        ("tpEmit", "1") => "Prestador",
        ("tpEmit", "2") => "Tomador",
        ("tpEmit", "3") => "Intermediário",
        ("cStat", "100") => "NFS-e Gerada",
        ("cStat", "102") => "NFS-e de Decisão Judicial ou Administrativa",
        ("cStat", "103") => "NFS-e Avulsa",
        ("cStat", "107") => "NFS-e MEI",
        ("finNFSe", "0") => "NFS-e regular",
        ("finNFSe", "1") => "NFS-e de crédito",
        ("finNFSe", "2") => "NFS-e de débito",
        ("opSimpNac", "1") => "Não Optante",
        ("opSimpNac", "2") => "Optante - Microempreendedor Individual (MEI)",
        ("opSimpNac", "3") => "Optante - Microempresa ou Empresa de Pequeno Porte (ME/EPP)",
        ("opSimpNac", "4") => "Optante Pendente",
        ("regApTribSN", "1") => {
            "Regime de apuração dos tributos federais e municipal pelo Simples Nacional"
        }
        ("regApTribSN", "2") => {
            "Regime de apuração dos tributos federais pelo SN e o ISSQN pela NFS-e conforme \
             respectiva legislação municipal do tributo"
        }
        ("regApTribSN", "3") => {
            "Regime de apuração dos tributos federais e municipal pela NFS-e conforme \
             respectivas legislações federal e municipal de cada tributo"
        }
        ("regApIBSCBSSN", "1") => "IBS e CBS apurados pelo SN",
        ("regApIBSCBSSN", "2") => "CBS apurada pelo SN e IBS apurado pelo regime regular",
        ("regApIBSCBSSN", "3") => "IBS e CBS apurados pelo regime regular",
        ("cAtvSN", "07") => {
            "Prestação de serviços, cessão de direitos, de uso ou de espaço com incidência do \
             ISS, tributados exclusivamente pelo Anexo III."
        }
        ("cAtvSN", "08") => {
            "Prestação de serviços contábeis autorizados a pagar o ISS em valor fixo em guia do \
             Município - Anexo III."
        }
        ("cAtvSN", "09") => "Prestação de serviços - Sujeitos ao Fator “R” – Anexo III ou V.",
        ("cAtvSN", "10") => {
            "Prestação de serviços de transporte municipal rodoviário, metroviário, ferroviário \
             e aquaviário de passageiros relacionados no subitem 16.01 da lista anexa à LC \
             116/2003 - Anexo III."
        }
        ("cAtvSN", "11") => {
            "Locação de bens móveis e operações com serviços, bens imateriais e direitos, \
             inclusive com bens imóveis, sem incidência de ISS - Anexo III."
        }
        ("cAtvSN", "12") => {
            "Prestação de serviços da área da construção civil relacionados nos subitens 7.02 e \
             7.05 da lista anexa à LC 116/2003 - Anexo III."
        }
        ("cAtvSN", "13") => {
            "Prestação de serviços da área da construção civil relacionados nos subitens 7.02 e \
             7.05 da lista anexa à LC 116/2003 - Anexo IV."
        }
        ("cAtvSN", "14") => "Prestação de serviços - Anexo IV.",
        ("cAtvSN", "90") => "Operações não tributadas.",
        ("tribISSQN", "1") => "Operação tributável",
        ("tribISSQN", "2") => "Imunidade",
        ("tribISSQN", "3") => "Exportação de serviço",
        ("tribISSQN", "4") => "Não Incidência",
        ("regEspTrib", "0") => "Nenhum",
        ("regEspTrib", "1") => "Ato Cooperado (Cooperativa)",
        ("regEspTrib", "2") => "Estimativa",
        ("regEspTrib", "3") => "Microempresa Municipal",
        ("regEspTrib", "4") => "Notário ou Registrador",
        ("regEspTrib", "5") => "Profissional Autônomo",
        ("regEspTrib", "6") => "Sociedade de Profissionais",
        ("regEspTrib", "9") => "Outros",
        ("tpImunidade", "0") => "Imunidade (tipo não informado na nota de origem)",
        ("tpImunidade", "1") => "Patrimônio, renda ou serviços, uns dos outros",
        ("tpImunidade", "2") => "Entidades religiosas e templos de qualquer culto",
        ("tpImunidade", "3") => "Patrimônio, renda ou serviços dos partidos políticos",
        ("tpImunidade", "4") => "Livros, jornais, periódicos e o papel destinado a sua impressão",
        ("tpImunidade", "5") => "Fonogramas e videofonogramas musicais produzidos no Brasil",
        ("tpSusp", "1") => "Exigibilidade Suspensa por Decisão Judicial",
        ("tpSusp", "2") => "Exigibilidade Suspensa por Processo Administrativo",
        ("tpBM", "1") => "Isenção",
        ("tpBM", "2") => "Redução da BC em percentual",
        ("tpBM", "3") => "Redução da BC em R$",
        ("tpBM", "4") => "Alíquota Diferenciada",
        ("tpRetISSQN", "1") => "Não Retido",
        ("tpRetISSQN", "2") => "Retido pelo Tomador",
        ("tpRetISSQN", "3") => "Retido pelo Intermediário",
        ("tpRetPisCofins", "0") => "PIS/COFINS/CSLL Não Retidos",
        ("tpRetPisCofins", "1") => "PIS/COFINS Retido",
        ("tpRetPisCofins", "2") => "PIS/COFINS Não Retido",
        ("tpRetPisCofins", "3") => "PIS/COFINS/CSLL Retidos",
        ("tpRetPisCofins", "4") => "PIS/COFINS Retidos, CSLL Não Retido",
        ("tpRetPisCofins", "5") => "PIS Retido, COFINS/CSLL Não Retido",
        ("tpRetPisCofins", "6") => "COFINS Retido, PIS/CSLL Não Retido",
        ("tpRetPisCofins", "7") => "PIS Não Retido, COFINS/CSLL Retidos",
        ("tpRetPisCofins", "8") => "PIS/COFINS Não Retidos, CSLL Retido",
        ("tpRetPisCofins", "9") => "COFINS Não Retido, PIS/CSLL Retidos",
        _ => return None,
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_municipio_e_estado() {
        assert_eq!(municipio("5210000"), Some("Inhumas"));
        assert_eq!(municipio("1100015"), Some("Alta Floresta D'Oeste"));
        assert_eq!(municipio("52"), None);
        assert_eq!(uf("5210000"), Some("GO"));
        assert_eq!(uf(""), None);
    }
}
