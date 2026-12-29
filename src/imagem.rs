//! Desenha o PDF da nota para mostrar dentro do programa.

use std::path::Path;

use eframe::egui::ColorImage;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

use crate::danfse;
use crate::erro::{Erro, Resultado};
use crate::modelo::Situacao;

/// Pixels por ponto do PDF. Dá uma página de uns 1.500 pixels de largura, que continua
/// nítida em monitor grande.
const ESCALA: f32 = 2.5;

/// Parte do XML guardado, então funciona mesmo que a pessoa tenha salvado só o XML.
/// `maior_lado` é o que a placa de vídeo aceita. Passar dele derruba o programa.
pub fn da_nota(xml: &Path, situacao: Situacao, maior_lado: usize) -> Resultado<ColorImage> {
    do_pdf(danfse::gerar(&std::fs::read(xml)?, situacao)?, maior_lado)
}

fn do_pdf(pdf: Vec<u8>, maior_lado: usize) -> Resultado<ColorImage> {
    let pdf = Pdf::new(pdf).map_err(|_| Erro::PdfNaoGerado)?;
    let pagina = pdf.pages().first().ok_or(Erro::PdfNaoGerado)?;
    let (largura, altura) = pagina.render_dimensions();
    // Um pixel a menos, porque o tamanho é arredondado para cima.
    let cabe = maior_lado.saturating_sub(1) as f32 / largura.max(altura);
    let escala = ESCALA.min(cabe);
    let desenho = render(
        pagina,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: escala,
            y_scale: escala,
            bg_color: WHITE,
        },
    );
    let tamanho = [usize::from(desenho.width()), usize::from(desenho.height())];
    Ok(ColorImage::from_rgba_premultiplied(
        tamanho,
        desenho.data_as_u8_slice(),
    ))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn desenha_a_pagina_inteira() {
        let xml = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/exemplos/nota.xml");
        let imagem = da_nota(&xml, Situacao::Normal, 8192).unwrap();
        let [largura, altura] = imagem.resolution();
        assert!((1480..1500).contains(&largura) && (2090..2110).contains(&altura));
        let escuros = imagem.pixels().iter().filter(|p| p.r() < 100).count();
        assert!(escuros > 20_000, "a página saiu quase vazia: {escuros}");

        let menor = da_nota(&xml, Situacao::Normal, 2048).unwrap();
        let [largura, altura] = menor.resolution();
        assert!(largura < altura && (2000..=2048).contains(&altura));
    }
}
