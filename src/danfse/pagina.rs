//! Desenho da página: fontes, texto, linhas e QR Code. Medidas em centímetros, a partir do
//! canto superior esquerdo, como na nota técnica.

use std::path::PathBuf;
use std::sync::OnceLock;

use krilla::Document;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};
use qrcodegen::{QrCode, QrCodeEcc};

use crate::erro::{Erro, Resultado};

pub const LARGURA: f32 = 21.0;
pub const ALTURA: f32 = 29.7;

const PONTOS_POR_CM: f32 = 72.0 / 2.54;
const PRETO: [u8; 3] = [0; 3];
const VERMELHO: [u8; 3] = [255, 0, 0];
/// 5% de preto.
const SOMBRA: [u8; 3] = [242; 3];
/// 35% de preto.
const MARCA: [u8; 3] = [166; 3];

static LOGO: &[u8] = include_bytes!("dados/logo.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letra {
    /// Arial negrito, nos títulos.
    Titulo,
    /// Microsoft Sans Serif, no conteúdo.
    Conteudo,
    /// Arial normal, na marca d'água.
    Marca,
}

pub struct Fontes {
    titulo: Vec<u8>,
    conteudo: Vec<u8>,
    marca: Vec<u8>,
}

impl Fontes {
    /// As fontes vêm do computador: são da Microsoft e não podem ir junto com o programa.
    pub fn do_sistema() -> Resultado<&'static Self> {
        static FONTES: OnceLock<Option<Fontes>> = OnceLock::new();
        FONTES
            .get_or_init(|| {
                Some(Fontes {
                    titulo: carregar(&["arialbd.ttf", "LiberationSans-Bold.ttf"])?,
                    conteudo: carregar(&[
                        "micross.ttf",
                        "arial.ttf",
                        "LiberationSans-Regular.ttf",
                    ])?,
                    marca: carregar(&["arial.ttf", "LiberationSans-Regular.ttf"])?,
                })
            })
            .as_ref()
            .ok_or(Erro::SemFontes)
    }

    fn dados(&self, letra: Letra) -> &[u8] {
        match letra {
            Letra::Titulo => &self.titulo,
            Letra::Conteudo => &self.conteudo,
            Letra::Marca => &self.marca,
        }
    }
}

/// Primeira fonte da lista que existir. As Liberation servem para testar fora do Windows.
fn carregar(nomes: &[&str]) -> Option<Vec<u8>> {
    let windows = std::env::var_os("WINDIR").map_or_else(|| "C:\\Windows".into(), PathBuf::from);
    let pastas = [
        windows.join("Fonts"),
        PathBuf::from("/usr/share/fonts/truetype/liberation"),
    ];
    nomes.iter().find_map(|nome| {
        pastas
            .iter()
            .filter_map(|pasta| std::fs::read(pasta.join(nome)).ok())
            .find(|dados| ttf_parser::Face::parse(dados, 0).is_ok())
    })
}

struct Escrito {
    x: f32,
    /// Linha de base.
    y: f32,
    letra: Letra,
    tamanho: f32,
    vermelho: bool,
    texto: String,
}

/// Guarda o que vai na página. A ordem de desenho é sempre a mesma: sombras, marca d'água,
/// imagens, linhas e textos, para a marca não cobrir a leitura.
pub struct Pagina<'a> {
    fontes: &'a Fontes,
    faces: [ttf_parser::Face<'a>; 3],
    sombras: Vec<[f32; 4]>,
    linhas: Vec<f32>,
    escritos: Vec<Escrito>,
    pub marca: Option<&'static str>,
    qr: Option<(f32, f32, f32, QrCode)>,
    logo: Option<[f32; 3]>,
}

impl<'a> Pagina<'a> {
    pub fn nova(fontes: &'a Fontes) -> Resultado<Self> {
        let face =
            |letra| ttf_parser::Face::parse(fontes.dados(letra), 0).map_err(|_| Erro::SemFontes);
        Ok(Self {
            fontes,
            faces: [
                face(Letra::Titulo)?,
                face(Letra::Conteudo)?,
                face(Letra::Marca)?,
            ],
            sombras: vec![],
            linhas: vec![],
            escritos: vec![],
            marca: None,
            qr: None,
            logo: None,
        })
    }

    pub fn sombra(&mut self, x: f32, y: f32, largura: f32, altura: f32) {
        self.sombras.push([x, y, largura, altura]);
    }

    /// Linha de divisão entre blocos, de um lado ao outro.
    pub fn linha(&mut self, y: f32) {
        self.linhas.push(y);
    }

    pub fn logo(&mut self, x: f32, y: f32, largura: f32) {
        self.logo = Some([x, y, largura]);
    }

    pub fn qr(&mut self, x: f32, y: f32, lado: f32, endereco: &str) -> Resultado<()> {
        let codigo =
            QrCode::encode_text(endereco, QrCodeEcc::Medium).map_err(|_| Erro::PdfNaoGerado)?;
        self.qr = Some((x, y, lado, codigo));
        Ok(())
    }

    pub fn escrever(&mut self, x: f32, y: f32, letra: Letra, tamanho: f32, texto: &str) {
        self.escritos.push(Escrito {
            x,
            y,
            letra,
            tamanho,
            vermelho: false,
            texto: texto.to_string(),
        });
    }

    pub fn escrever_no_meio(
        &mut self,
        meio: f32,
        y: f32,
        tamanho: f32,
        vermelho: bool,
        texto: &str,
    ) {
        let largura = self.medir(Letra::Titulo, tamanho, texto);
        self.escritos.push(Escrito {
            x: meio - largura / 2.0,
            y,
            letra: Letra::Titulo,
            tamanho,
            vermelho,
            texto: texto.to_string(),
        });
    }

    /// Apaga sombras, linhas e textos a partir desta altura, para montar de novo.
    pub fn desfazer_abaixo_de(&mut self, y: f32) {
        self.sombras.retain(|s| s[1] < y);
        self.linhas.retain(|l| *l < y);
        self.escritos.retain(|e| e.y < y);
    }

    #[cfg(test)]
    pub fn textos(&self) -> Vec<&str> {
        self.escritos.iter().map(|e| e.texto.as_str()).collect()
    }

    pub fn medir(&self, letra: Letra, tamanho: f32, texto: &str) -> f32 {
        let face = &self.faces[letra as usize];
        let unidades: u32 = texto
            .chars()
            .map(|c| {
                let glifo = face.glyph_index(c).unwrap_or_default();
                u32::from(face.glyph_hor_advance(glifo).unwrap_or_default())
            })
            .sum();
        unidades as f32 / f32::from(face.units_per_em()) * tamanho / PONTOS_POR_CM
    }

    /// Corta com reticências o que não couber na largura.
    pub fn caber(&self, letra: Letra, tamanho: f32, largura: f32, texto: &str) -> String {
        if self.medir(letra, tamanho, texto) <= largura {
            return texto.to_string();
        }
        let mut cortado = texto.to_string();
        while cortado.pop().is_some() {
            let tentativa = format!("{}...", cortado.trim_end());
            if self.medir(letra, tamanho, &tentativa) <= largura {
                return tentativa;
            }
        }
        String::new()
    }

    /// Quebra em linhas pelos espaços. Palavra maior que a linha é partida.
    pub fn quebrar(&self, letra: Letra, tamanho: f32, largura: f32, texto: &str) -> Vec<String> {
        let mut linhas = vec![];
        for paragrafo in texto.lines() {
            let mut linha = String::new();
            for palavra in paragrafo.split_whitespace() {
                let junto = if linha.is_empty() {
                    palavra.to_string()
                } else {
                    format!("{linha} {palavra}")
                };
                if self.medir(letra, tamanho, &junto) <= largura {
                    linha = junto;
                    continue;
                }
                if !linha.is_empty() {
                    linhas.push(std::mem::take(&mut linha));
                }
                for c in palavra.chars() {
                    linha.push(c);
                    if self.medir(letra, tamanho, &linha) > largura {
                        linha.pop();
                        linhas.push(std::mem::replace(&mut linha, c.to_string()));
                    }
                }
            }
            if !linha.is_empty() {
                linhas.push(linha);
            }
        }
        linhas
    }

    pub fn finalizar(self, titulo: &str) -> Resultado<Vec<u8>> {
        let fonte =
            |letra| Font::new(self.fontes.dados(letra).to_vec().into(), 0).ok_or(Erro::SemFontes);
        let fontes = [
            fonte(Letra::Titulo)?,
            fonte(Letra::Conteudo)?,
            fonte(Letra::Marca)?,
        ];
        let tamanho = PageSettings::from_wh(LARGURA * PONTOS_POR_CM, ALTURA * PONTOS_POR_CM)
            .ok_or(Erro::PdfNaoGerado)?;
        let mut documento = Document::new();
        documento.set_metadata(krilla::metadata::Metadata::new().title(titulo.to_string()));
        let mut pagina = documento.start_page_with(tamanho);
        let mut s = pagina.surface();

        pintar(&mut s, SOMBRA);
        for [x, y, largura, altura] in &self.sombras {
            retangulos(&mut s, &[[*x, *y, *largura, *altura]]);
        }
        if let Some(texto) = self.marca {
            self.desenhar_marca(&mut s, &fontes[Letra::Marca as usize], texto);
        }
        if let Some([x, y, largura]) = self.logo {
            desenhar_logo(&mut s, x, y, largura)?;
        }
        if let Some((x, y, lado, codigo)) = &self.qr {
            desenhar_qr(&mut s, *x, *y, *lado, codigo);
        }
        self.desenhar_linhas(&mut s);

        s.set_stroke(None);
        for e in &self.escritos {
            pintar(&mut s, if e.vermelho { VERMELHO } else { PRETO });
            s.draw_text(
                Point::from_xy(e.x * PONTOS_POR_CM, e.y * PONTOS_POR_CM),
                fontes[e.letra as usize].clone(),
                e.tamanho,
                &e.texto,
                false,
                TextDirection::LeftToRight,
            );
        }
        s.finish();
        pagina.finish();
        documento.finish().map_err(|_| Erro::PdfNaoGerado)
    }

    /// Na diagonal, no meio da página.
    fn desenhar_marca(&self, s: &mut Surface<'_>, fonte: &Font, texto: &str) {
        const TAMANHO: f32 = 90.0;
        let largura = self.medir(Letra::Marca, TAMANHO, texto) * PONTOS_POR_CM;
        let meio = (LARGURA / 2.0 * PONTOS_POR_CM, ALTURA / 2.0 * PONTOS_POR_CM);
        pintar(s, MARCA);
        s.push_transform(&Transform::from_translate(meio.0, meio.1));
        s.push_transform(&Transform::from_rotate(-55.0));
        s.draw_text(
            Point::from_xy(-largura / 2.0, TAMANHO / 3.0),
            fonte.clone(),
            TAMANHO,
            texto,
            false,
            TextDirection::LeftToRight,
        );
        s.pop();
        s.pop();
    }

    fn desenhar_linhas(&self, s: &mut Surface<'_>) {
        const MARGEM: f32 = 0.2;
        s.set_fill(None);
        s.set_stroke(Some(traco(0.5)));
        for y in &self.linhas {
            let mut caminho = PathBuilder::new();
            caminho.move_to(0.3 * PONTOS_POR_CM, y * PONTOS_POR_CM);
            caminho.line_to((LARGURA - 0.3) * PONTOS_POR_CM, y * PONTOS_POR_CM);
            if let Some(caminho) = caminho.finish() {
                s.draw_path(&caminho);
            }
        }
        s.set_stroke(Some(traco(1.0)));
        retangulos(
            s,
            &[[
                MARGEM,
                MARGEM,
                LARGURA - 2.0 * MARGEM,
                ALTURA - 2.0 * MARGEM,
            ]],
        );
        s.set_stroke(None);
    }
}

fn traco(largura: f32) -> Stroke {
    Stroke {
        paint: cor(PRETO).into(),
        width: largura,
        ..Default::default()
    }
}

fn cor([r, g, b]: [u8; 3]) -> rgb::Color {
    rgb::Color::new(r, g, b)
}

fn pintar(s: &mut Surface<'_>, tom: [u8; 3]) {
    s.set_stroke(None);
    s.set_fill(Some(Fill {
        paint: cor(tom).into(),
        ..Default::default()
    }));
}

fn retangulos(s: &mut Surface<'_>, medidas: &[[f32; 4]]) {
    let mut caminho = PathBuilder::new();
    for medida in medidas {
        let [x, y, largura, altura] = medida.map(|m| m * PONTOS_POR_CM);
        if let Some(retangulo) = Rect::from_xywh(x, y, largura, altura) {
            caminho.push_rect(retangulo);
        }
    }
    if let Some(caminho) = caminho.finish() {
        s.draw_path(&caminho);
    }
}

fn desenhar_logo(s: &mut Surface<'_>, x: f32, y: f32, largura: f32) -> Resultado<()> {
    let logo = Image::from_png(LOGO.to_vec().into(), true).map_err(|_| Erro::PdfNaoGerado)?;
    let (px, py) = logo.size();
    let largura = largura * PONTOS_POR_CM;
    let tamanho =
        Size::from_wh(largura, largura * py as f32 / px as f32).ok_or(Erro::PdfNaoGerado)?;
    s.push_transform(&Transform::from_translate(
        x * PONTOS_POR_CM,
        y * PONTOS_POR_CM,
    ));
    s.draw_image(logo, tamanho);
    s.pop();
    Ok(())
}

fn desenhar_qr(s: &mut Surface<'_>, x: f32, y: f32, lado: f32, codigo: &QrCode) {
    let modulo = lado / codigo.size() as f32;
    let mut escuros = vec![];
    for linha in 0..codigo.size() {
        let mut coluna = 0;
        while coluna < codigo.size() {
            let inicio = coluna;
            while coluna < codigo.size() && codigo.get_module(coluna, linha) {
                coluna += 1;
            }
            if coluna > inicio {
                escuros.push([
                    x + inicio as f32 * modulo,
                    y + linha as f32 * modulo,
                    (coluna - inicio) as f32 * modulo,
                    modulo,
                ]);
            }
            coluna += 1;
        }
    }
    pintar(s, PRETO);
    retangulos(s, &escuros);
}
