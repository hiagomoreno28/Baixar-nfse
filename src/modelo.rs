//! Tipos usados pelo programa inteiro.

use std::fmt;

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

/// Valor em centavos, para não haver erro de arredondamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Centavos(pub i64);

impl Centavos {
    /// Lê o valor como vem no XML (`1450.00`), sem passar por número de ponto flutuante.
    /// Casas além da segunda são arredondadas.
    pub fn do_xml(texto: &str) -> Option<Self> {
        let texto = texto.trim();
        let (negativo, texto) = match texto.strip_prefix('-') {
            Some(resto) => (true, resto),
            None => (false, texto),
        };
        let (inteiro, fracao) = texto.split_once('.').unwrap_or((texto, ""));
        let so_digitos = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
        if inteiro.is_empty() || !so_digitos(inteiro) || !so_digitos(fracao) {
            return None;
        }
        let casa = |i: usize| fracao.as_bytes().get(i).map_or(0, |b| i64::from(b - b'0'));
        let total = inteiro
            .parse::<i64>()
            .ok()?
            .checked_mul(100)?
            .checked_add(casa(0) * 10 + casa(1) + i64::from(casa(2) >= 5))?;
        Some(Self(if negativo { -total } else { total }))
    }
}

/// Como aparece nas telas e no PDF: `1.450,00`.
impl fmt::Display for Centavos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let centavos = self.0.unsigned_abs();
        let inteiro = (centavos / 100).to_string();
        let mut com_pontos = String::new();
        for (i, digito) in inteiro.chars().enumerate() {
            if i > 0 && (inteiro.len() - i).is_multiple_of(3) {
                com_pontos.push('.');
            }
            com_pontos.push(digito);
        }
        let sinal = if self.0 < 0 { "-" } else { "" };
        write!(f, "{sinal}{com_pontos},{:02}", centavos % 100)
    }
}

/// Troca cada `#` por um caractere. Texto de outro tamanho sai como veio.
pub(crate) fn mascara(texto: &str, modelo: &str) -> String {
    if texto.chars().count() != modelo.matches('#').count() {
        return texto.to_string();
    }
    let mut letras = texto.chars();
    modelo
        .chars()
        .filter_map(|c| if c == '#' { letras.next() } else { Some(c) })
        .collect()
}

/// CNPJ ou CPF sem pontuação. É texto porque o CNPJ pode ter letras.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Documento(pub String);

impl Documento {
    /// Só letras maiúsculas e números, para comparar e montar caminhos.
    pub fn normalizado(&self) -> String {
        self.0
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .collect()
    }

    /// O que matriz e filiais têm em comum. `None` se não for CNPJ.
    pub fn raiz(&self) -> Option<String> {
        let puro = self.normalizado();
        (puro.len() == 14).then(|| puro[..8].to_string())
    }

    /// Outro CNPJ da mesma empresa: matriz e filiais têm os 8 primeiros caracteres iguais.
    pub fn e_outro_estabelecimento_de(&self, outro: &Documento) -> bool {
        let (este, outro) = (self.normalizado(), outro.normalizado());
        este.len() == 14 && outro.len() == 14 && este != outro && este[..8] == outro[..8]
    }

    pub fn e_matriz(&self) -> bool {
        self.estabelecimento().as_deref() == Some("Matriz")
    }

    /// `Matriz` ou `Filial 0002`, pelo número depois da barra. `None` se não for CNPJ.
    pub fn estabelecimento(&self) -> Option<String> {
        let puro = self.normalizado();
        (puro.len() == 14).then(|| match &puro[8..12] {
            "0001" => "Matriz".into(),
            ordem => format!("Filial {ordem}"),
        })
    }

    /// CNPJ de outro estabelecimento desta empresa, pelo número (`2`) ou pelo CNPJ inteiro.
    /// O erro é uma frase para a tela.
    pub fn filial(&self, digitado: &str) -> Result<Documento, &'static str> {
        let (este, digitado) = (self.normalizado(), Documento(digitado.into()).normalizado());
        if este.len() != 14 {
            return Err("Esta empresa não tem CNPJ.");
        }
        let sem_digitos = match digitado.len() {
            14 => digitado[..12].to_string(),
            1..=4 => format!("{}{digitado:0>4}", &este[..8]),
            _ => return Err("Digite o número da filial, como 0002, ou o CNPJ dela inteiro."),
        };
        if sem_digitos[..8] != este[..8] {
            return Err("Esse CNPJ é de outra empresa. Os 8 primeiros números têm de ser iguais.");
        }
        if sem_digitos[8..] == *"0000" {
            return Err("O número da filial começa em 0001.");
        }
        let completo = com_digitos(&sem_digitos);
        if digitado.len() == 14 && digitado != completo {
            return Err("Esse CNPJ não confere. Veja se algum número foi trocado.");
        }
        if completo == este {
            return Err("Esse é o CNPJ que já está escolhido.");
        }
        Ok(Documento(completo))
    }

    /// `99.999.001/0001-00`.
    pub fn formatado(&self) -> String {
        let puro = self.normalizado();
        match puro.len() {
            11 => mascara(&puro, "###.###.###-##"),
            _ => mascara(&puro, "##.###.###/####-##"),
        }
    }
}

/// Completa os 12 primeiros caracteres do CNPJ com os dois dígitos verificadores. Letra vale
/// o código dela menos 48, como no CNPJ alfanumérico.
fn com_digitos(inicio: &str) -> String {
    let mut cnpj = inicio.to_string();
    for _ in 0..2 {
        let soma: u32 = cnpj
            .bytes()
            .rev()
            .zip((2..=9).cycle())
            .map(|(letra, peso)| u32::from(letra - b'0') * peso)
            .sum();
        let digito = match soma % 11 {
            0 | 1 => 0,
            resto => 11 - resto,
        };
        cnpj.push_str(&digito.to_string());
    }
    cnpj
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Competencia {
    pub ano: i32,
    pub mes: u32,
}

impl Competencia {
    pub fn de(dia: NaiveDate) -> Self {
        Self {
            ano: dia.year(),
            mes: dia.month(),
        }
    }

    pub fn anterior(self) -> Self {
        match self.mes {
            1 => Self {
                ano: self.ano - 1,
                mes: 12,
            },
            mes => Self {
                mes: mes - 1,
                ..self
            },
        }
    }

    pub fn seguinte(self) -> Self {
        match self.mes {
            12 => Self {
                ano: self.ano + 1,
                mes: 1,
            },
            mes => Self {
                mes: mes + 1,
                ..self
            },
        }
    }

    /// `novembro`.
    pub fn nome_do_mes(self) -> &'static str {
        const MESES: [&str; 12] = [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ];
        (self.mes as usize)
            .checked_sub(1)
            .and_then(|i| MESES.get(i))
            .copied()
            .unwrap_or("mês inválido")
    }

    /// `novembro de 2026`.
    pub fn por_extenso(self) -> String {
        format!("{} de {}", self.nome_do_mes(), self.ano)
    }

    /// `Novembro de 2026`, para começar uma frase.
    pub fn titulo(self) -> String {
        let mut nome = self.por_extenso();
        if let Some(letra) = nome.get_mut(..1) {
            letra.make_ascii_uppercase();
        }
        nome
    }

    /// Lê o nome da pasta do mês, como `2026-11`.
    pub fn da_pasta(nome: &str) -> Option<Self> {
        let (ano, mes) = nome.split_once('-')?;
        let lida = Self {
            ano: ano.parse().ok()?,
            mes: mes.parse().ok()?,
        };
        ((1..=12).contains(&lida.mes) && lida.to_string() == nome).then_some(lida)
    }

    /// `11/2026`.
    pub fn com_barra(self) -> String {
        format!("{:02}/{}", self.mes, self.ano)
    }
}

/// Como aparece no nome da pasta: `2026-11`.
impl fmt::Display for Competencia {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.ano, self.mes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pessoa {
    pub documento: Documento,
    pub nome: String,
}

impl Pessoa {
    /// Nome para as telas. Matriz e filiais têm a mesma razão social, então a filial leva o
    /// número.
    pub fn nome_com_filial(&self) -> String {
        match self.documento.estabelecimento() {
            Some(qual) if qual != "Matriz" => format!("{}, {}", self.nome, qual.to_lowercase()),
            _ => self.nome.clone(),
        }
    }
}

/// Posição da empresa consultada na nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tipo {
    Prestada,
    Tomada,
    Intermediada,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FiltroNotas {
    #[default]
    Ambas,
    Prestadas,
    Tomadas,
}

impl FiltroNotas {
    /// Nota em que a empresa é intermediária só entra em `Ambas`.
    pub fn inclui(self, tipo: Tipo) -> bool {
        match self {
            FiltroNotas::Ambas => true,
            FiltroNotas::Prestadas => tipo == Tipo::Prestada,
            FiltroNotas::Tomadas => tipo == Tipo::Tomada,
        }
    }
}

/// Botões "XML e PDF", "XML" e "PDF" da tela Baixar notas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Arquivos {
    #[default]
    XmlEPdf,
    Xml,
    Pdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Situacao {
    #[default]
    Normal,
    Cancelada,
    Substituida,
}

/// Campos federais como vêm no XML. `None` é campo ausente.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TributosFederais {
    pub ret_irrf: Option<Centavos>,
    pub ret_cp: Option<Centavos>,
    pub ret_csll: Option<Centavos>,
    pub pis: Option<Centavos>,
    pub cofins: Option<Centavos>,
    /// `tpRetPisCofins`, de 0 a 9.
    pub codigo_retencao: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nota {
    pub chave: String,
    pub numero: String,
    pub emissao: NaiveDate,
    /// Vem de `dCompet`, não da emissão.
    pub competencia: Competencia,
    /// `dCompet` inteiro. Há quem lance a nota no Domínio por ele.
    pub dia_da_competencia: NaiveDate,
    pub prestador: Pessoa,
    pub tomador: Option<Pessoa>,
    pub intermediario: Option<Pessoa>,
    pub descricao: String,
    pub valor_servico: Centavos,
    pub valor_iss: Option<Centavos>,
    pub iss_retido: bool,
    pub federais: TributosFederais,
    pub total_retido: Option<Centavos>,
    pub valor_liquido: Option<Centavos>,
    pub situacao: Situacao,
}

/// Espera a letra já em minúscula.
pub(crate) fn sem_acento(letra: char) -> char {
    match letra {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        outra => outra,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_valores_do_xml() {
        let ler = |t| Centavos::do_xml(t).map(|c| c.0);
        assert_eq!(ler("1450.00"), Some(145_000));
        assert_eq!(ler("1450"), Some(145_000));
        assert_eq!(ler("0.5"), Some(50));
        assert_eq!(ler("9.425"), Some(943));
        assert_eq!(ler("-1.10"), Some(-110));
        assert_eq!(ler(""), None);
        assert_eq!(ler("1.450,00"), None);
    }

    #[test]
    fn acha_o_cnpj_da_filial() {
        let matriz = Documento("99999001000159".into());
        let filial = |digitado| matriz.filial(digitado).map(|d| d.0);
        let segunda = Ok("99999001000230".to_string());
        for digitado in ["2", "0002", " 02 ", "99.999.001/0002-30"] {
            assert_eq!(filial(digitado), segunda, "{digitado}");
        }
        for digitado in [
            "",
            "0",
            "12345",
            "1",
            "99.999.001/0002-31",
            "99.999.002/0002-30",
            "99.999.001/0001-59",
            "é",
        ] {
            assert!(filial(digitado).is_err(), "{digitado}");
        }
        // Exemplo da Receita Federal para o CNPJ com letras.
        assert_eq!(com_digitos("12ABC34501DE"), "12ABC34501DE35");
    }

    #[test]
    fn escreve_como_na_tela() {
        assert_eq!(Centavos(123_456_789).to_string(), "1.234.567,89");
        assert_eq!(Centavos(-5).to_string(), "-0,05");
        let cnpj = Documento("99999001000100".into());
        assert_eq!(cnpj.formatado(), "99.999.001/0001-00");
        let janeiro = Competencia { ano: 2027, mes: 1 };
        assert_eq!(janeiro.anterior().por_extenso(), "dezembro de 2026");
        assert_eq!(janeiro.anterior().seguinte(), janeiro);
    }
}
