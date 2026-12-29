//! Peças usadas por todas as telas: textos, ícones, botões, cartões e tabelas.

use eframe::egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Galley, Layout, Margin,
    Painter, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
    WidgetInfo, pos2, text::LayoutJob, text::TextWrapping, vec2,
};
use std::sync::Arc;

use crate::tema::{Cores, cores, media, mono, normal};

pub const ALTURA_DO_BOTAO: f32 = 44.0;
const RAIO: u8 = 14;
const RAIO_DO_BOTAO: u8 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icone {
    Baixar,
    Importar,
    Documento,
    Chave,
    Ajustes,
    Pasta,
    Empresa,
    Certo,
    Alerta,
    Relogio,
    Cadeado,
    Esquerda,
    Direita,
    Baixo,
    Fechar,
    Maximizar,
    Minimizar,
}

/// Desenha numa grade de 24 por 24, no estilo dos ícones de linha.
pub fn icone(pincel: &Painter, qual: Icone, centro: Pos2, tamanho: f32, cor: Color32) {
    let escala = tamanho / 24.0;
    let traco = Stroke::new((1.6 * escala).max(1.1), cor);
    let ponto = |x: f32, y: f32| centro + vec2(x - 12.0, y - 12.0) * escala;
    let linha = |pontos: &[(f32, f32)]| {
        let pontos: Vec<Pos2> = pontos.iter().map(|&(x, y)| ponto(x, y)).collect();
        for p in &pontos {
            pincel.circle_filled(*p, traco.width / 2.0, cor);
        }
        pincel.line(pontos, traco);
    };
    let circulo = |x: f32, y: f32, raio: f32| {
        pincel.circle_stroke(ponto(x, y), raio * escala, traco);
    };
    let caixa = |x1: f32, y1: f32, x2: f32, y2: f32, raio: f32| {
        let onde = Rect::from_min_max(ponto(x1, y1), ponto(x2, y2));
        pincel.rect_stroke(onde, raio * escala, traco, StrokeKind::Middle);
    };
    match qual {
        Icone::Baixar => {
            linha(&[(12.0, 3.0), (12.0, 15.0)]);
            linha(&[(7.0, 10.5), (12.0, 15.5), (17.0, 10.5)]);
            linha(&[(4.0, 20.5), (20.0, 20.5)]);
        }
        Icone::Importar => {
            linha(&[(12.0, 16.0), (12.0, 4.0)]);
            linha(&[(7.0, 8.5), (12.0, 3.5), (17.0, 8.5)]);
            linha(&[(4.0, 20.5), (20.0, 20.5)]);
        }
        Icone::Documento => {
            linha(&[
                (14.0, 2.5),
                (5.0, 2.5),
                (5.0, 21.5),
                (19.0, 21.5),
                (19.0, 7.5),
                (14.0, 2.5),
            ]);
            linha(&[(14.0, 2.5), (14.0, 7.5), (19.0, 7.5)]);
            linha(&[(9.0, 13.0), (15.0, 13.0)]);
            linha(&[(9.0, 17.0), (15.0, 17.0)]);
        }
        Icone::Chave => {
            circulo(8.0, 16.0, 5.0);
            linha(&[(11.6, 12.4), (20.5, 3.5)]);
            linha(&[(16.0, 8.0), (19.0, 11.0)]);
        }
        Icone::Ajustes => {
            for (y, x) in [(6.0, 15.0), (12.0, 8.0), (18.0, 14.0)] {
                linha(&[(3.0, y), (x - 2.2, y)]);
                linha(&[(x + 2.2, y), (21.0, y)]);
                circulo(x, y, 2.2);
            }
        }
        Icone::Pasta => linha(&[
            (3.0, 5.0),
            (9.0, 5.0),
            (11.5, 8.0),
            (21.0, 8.0),
            (21.0, 19.5),
            (3.0, 19.5),
            (3.0, 5.0),
        ]),
        Icone::Empresa => {
            linha(&[(5.0, 21.0), (5.0, 3.0), (19.0, 3.0), (19.0, 21.0)]);
            linha(&[(2.5, 21.0), (21.5, 21.0)]);
            for y in [7.0, 11.0, 15.0] {
                linha(&[(9.0, y), (10.0, y)]);
                linha(&[(14.0, y), (15.0, y)]);
            }
            linha(&[(10.0, 21.0), (10.0, 18.5), (14.0, 18.5), (14.0, 21.0)]);
        }
        Icone::Certo => linha(&[(4.5, 12.5), (9.5, 17.5), (19.5, 6.5)]),
        Icone::Alerta => {
            linha(&[(12.0, 3.0), (22.0, 20.5), (2.0, 20.5), (12.0, 3.0)]);
            linha(&[(12.0, 9.5), (12.0, 14.0)]);
            linha(&[(12.0, 17.2), (12.0, 17.3)]);
        }
        Icone::Relogio => {
            circulo(12.0, 12.0, 9.5);
            linha(&[(12.0, 6.5), (12.0, 12.0), (15.5, 14.0)]);
        }
        Icone::Cadeado => {
            caixa(4.0, 11.0, 20.0, 21.0, 2.0);
            linha(&[
                (7.5, 11.0),
                (7.5, 7.0),
                (9.5, 3.5),
                (14.5, 3.5),
                (16.5, 7.0),
                (16.5, 11.0),
            ]);
        }
        Icone::Esquerda => linha(&[(15.0, 5.0), (8.0, 12.0), (15.0, 19.0)]),
        Icone::Direita => linha(&[(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)]),
        Icone::Baixo => linha(&[(5.0, 9.0), (12.0, 16.0), (19.0, 9.0)]),
        Icone::Fechar => {
            linha(&[(5.0, 5.0), (19.0, 19.0)]);
            linha(&[(19.0, 5.0), (5.0, 19.0)]);
        }
        Icone::Maximizar => caixa(5.0, 5.0, 19.0, 19.0, 2.0),
        Icone::Minimizar => linha(&[(4.0, 12.0), (20.0, 12.0)]),
    }
}

/// Ícone na linha do texto.
pub fn icone_solto(ui: &mut Ui, qual: Icone, tamanho: f32, cor: Color32) {
    let (onde, _) = ui.allocate_exact_size(Vec2::splat(tamanho), Sense::hover());
    icone(ui.painter(), qual, onde.center(), tamanho, cor);
}

pub fn texto(ui: &mut Ui, texto: impl Into<String>, letra: FontId, cor: Color32) -> Response {
    ui.label(LayoutJob::simple(
        texto.into(),
        letra,
        cor,
        ui.available_width(),
    ))
}

/// Texto numa linha só, cortado com reticências se passar da largura.
pub fn cortado(
    ui: &Ui,
    texto: impl Into<String>,
    letra: FontId,
    cor: Color32,
    largura: f32,
) -> Arc<Galley> {
    let mut arranjo = LayoutJob::simple_singleline(texto.into(), letra, cor);
    arranjo.wrap = TextWrapping::truncate_at_width(largura.max(0.0));
    ui.fonts_mut(|f| f.layout_job(arranjo))
}

/// Uma linha cortada, ocupando espaço na tela.
pub fn linha_cortada(ui: &mut Ui, texto: impl Into<String>, letra: FontId, cor: Color32) {
    let galley = cortado(ui, texto, letra, cor, ui.available_width());
    ui.label(galley);
}

pub struct Botao<'a> {
    texto: &'a str,
    icone: Option<Icone>,
    principal: bool,
    ativo: bool,
}

impl<'a> Botao<'a> {
    pub fn novo(texto: &'a str) -> Self {
        Self {
            texto,
            icone: None,
            principal: false,
            ativo: true,
        }
    }

    pub fn icone(mut self, icone: Icone) -> Self {
        self.icone = Some(icone);
        self
    }

    /// O verde. Só um por tela.
    pub fn principal(mut self) -> Self {
        self.principal = true;
        self
    }

    pub fn ativo(mut self, ativo: bool) -> Self {
        self.ativo = ativo;
        self
    }

    /// Verdadeiro se foi clicado.
    pub fn mostrar(self, ui: &mut Ui) -> bool {
        let c = cores(ui);
        let cor = if self.principal {
            c.texto_no_destaque
        } else {
            c.texto
        };
        let galley = ui
            .painter()
            .layout_no_wrap(self.texto.into(), media(14.5), cor);
        let do_icone = if self.icone.is_some() { 26.0 } else { 0.0 };
        let largura = galley.size().x + do_icone + 38.0;
        ui.add_enabled_ui(self.ativo, |ui| {
            let (onde, resposta) =
                ui.allocate_exact_size(vec2(largura, ALTURA_DO_BOTAO), Sense::click());
            descrever(&resposta, Role::Button, self.ativo, None, self.texto);
            let base = if self.principal {
                c.destaque
            } else {
                c.elevado
            };
            let fundo = realcar(&resposta, base, c);
            let borda = if self.principal { fundo } else { c.borda };
            ui.painter().rect(
                onde,
                RAIO_DO_BOTAO,
                fundo,
                Stroke::new(1.0, borda),
                StrokeKind::Inside,
            );
            foco(ui, &resposta, onde, RAIO_DO_BOTAO, c);
            let mut x = onde.min.x + 19.0;
            if let Some(qual) = self.icone {
                icone(
                    ui.painter(),
                    qual,
                    pos2(x + 8.0, onde.center().y),
                    17.0,
                    cor,
                );
                x += do_icone;
            }
            let y = onde.center().y - galley.size().y / 2.0;
            ui.painter().galley(pos2(x, y), galley, cor);
            clicavel(resposta).clicked()
        })
        .inner
    }
}

/// Só o ícone, sem fundo até passar o mouse.
pub fn botao_de_icone(ui: &mut Ui, qual: Icone, nome: &str, ativo: bool) -> bool {
    let c = cores(ui);
    ui.add_enabled_ui(ativo, |ui| {
        let (onde, resposta) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
        descrever(&resposta, Role::Button, ativo, None, nome);
        if resposta.hovered() {
            ui.painter().rect_filled(onde, 9, c.elevado);
        }
        foco(ui, &resposta, onde, 9, c);
        icone(ui.painter(), qual, onde.center(), 16.0, c.texto);
        clicavel(resposta).on_hover_text(nome).clicked()
    })
    .inner
}

pub fn descrever(resposta: &Response, papel: Role, ativo: bool, marcado: Option<bool>, nome: &str) {
    resposta.widget_info(|| match marcado {
        Some(marcado) => WidgetInfo::selected(papel, ativo, marcado, nome),
        None => WidgetInfo::labeled(papel, ativo, nome),
    });
}

pub fn clicavel(resposta: Response) -> Response {
    resposta.on_hover_cursor(CursorIcon::PointingHand)
}

/// Contorno de quem está usando o teclado.
pub fn foco(ui: &Ui, resposta: &Response, onde: Rect, raio: u8, c: Cores) {
    if resposta.has_focus() {
        ui.painter().rect_stroke(
            onde.expand(2.0),
            raio + 2,
            Stroke::new(1.5, c.destaque),
            StrokeKind::Outside,
        );
    }
}

fn realcar(resposta: &Response, cor: Color32, c: Cores) -> Color32 {
    if resposta.is_pointer_button_down_on() {
        cor.lerp_to_gamma(c.texto, 0.14)
    } else if resposta.hovered() {
        cor.lerp_to_gamma(c.texto, 0.07)
    } else {
        cor
    }
}

/// Botões lado a lado em que só um fica escolhido. Verdadeiro se mudou.
pub fn segmentos<T: Copy + PartialEq>(
    ui: &mut Ui,
    largura: f32,
    opcoes: &[(&str, T)],
    escolhida: &mut T,
) -> bool {
    let c = cores(ui);
    let (onde, _) = ui.allocate_exact_size(vec2(largura, 48.0), Sense::hover());
    ui.painter().rect(
        onde,
        RAIO_DO_BOTAO,
        c.campo,
        Stroke::new(1.0, c.borda),
        StrokeKind::Inside,
    );
    let dentro = onde.shrink(4.0);
    let cada = dentro.width() / opcoes.len() as f32;
    let mut mudou = false;
    for (i, (nome, valor)) in opcoes.iter().enumerate() {
        let canto = dentro.min + vec2(cada * i as f32, 0.0);
        let parte = Rect::from_min_size(canto, vec2(cada, dentro.height()));
        let resposta = ui.interact(
            parte,
            ui.scope_id().with(("segmento", *nome)),
            Sense::click(),
        );
        let marcado = *valor == *escolhida;
        descrever(&resposta, Role::RadioButton, true, Some(marcado), nome);
        if marcado {
            ui.painter().rect_filled(parte, 8, c.elevado);
        }
        foco(ui, &resposta, parte.shrink(2.0), 8, c);
        let forte = marcado || resposta.hovered();
        ui.painter().text(
            parte.center(),
            Align2::CENTER_CENTER,
            nome,
            media(14.0),
            if forte { c.texto } else { c.texto_secundario },
        );
        if clicavel(resposta).clicked() && !marcado {
            *escolhida = *valor;
            mudou = true;
        }
    }
    mudou
}

pub fn moldura(ui: &Ui) -> Frame {
    let c = cores(ui);
    Frame::new()
        .fill(c.cartao)
        .stroke(Stroke::new(1.0, c.borda))
        .corner_radius(CornerRadius::same(RAIO))
}

/// Cartão da largura toda.
pub fn cartao<R>(ui: &mut Ui, conteudo: impl FnOnce(&mut Ui) -> R) -> R {
    moldura(ui)
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            conteudo(ui)
        })
        .inner
}

/// O que fica à direita é montado antes, para o texto da esquerda saber quanto sobrou.
pub fn duas_pontas<R>(
    ui: &mut Ui,
    altura: f32,
    esquerda: impl FnOnce(&mut Ui),
    direita: impl FnOnce(&mut Ui) -> R,
) -> R {
    let tamanho = vec2(ui.available_width(), altura);
    ui.allocate_ui_with_layout(tamanho, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let resultado = direita(ui);
        ui.add_space(10.0);
        let sobra = ui.available_size();
        ui.allocate_ui_with_layout(sobra, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(sobra);
            esquerda(ui);
        });
        resultado
    })
    .inner
}

/// Duas linhas: a de cima forte e a de baixo apagada.
pub fn dois_textos(ui: &mut Ui, titulo: &str, tamanho: f32, detalhe: &str) {
    let c = cores(ui);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        let linhas = [
            cortado(ui, titulo, media(tamanho), c.texto, ui.available_width()),
            cortado(
                ui,
                detalhe,
                normal(13.0),
                c.texto_secundario,
                ui.available_width(),
            ),
        ];
        let altura = linhas[0].size().y + linhas[1].size().y + 3.0;
        ui.add_space(((ui.available_height() - altura) / 2.0).max(0.0));
        for linha in linhas {
            ui.label(linha);
        }
    });
}

/// Título da tela, com os botões à direita. Eles são montados da direita para a esquerda.
pub fn cabecalho<R>(
    ui: &mut Ui,
    titulo: &str,
    detalhe: &str,
    botoes: impl FnOnce(&mut Ui) -> R,
) -> R {
    let resultado = duas_pontas(
        ui,
        54.0,
        |ui| dois_textos(ui, titulo, 26.0, detalhe),
        botoes,
    );
    ui.add_space(16.0);
    resultado
}

/// Cartão com a empresa e um botão à direita.
pub fn cartao_da_empresa<R>(
    ui: &mut Ui,
    nome: &str,
    detalhe: &str,
    direita: impl FnOnce(&mut Ui) -> R,
) -> R {
    cartao(ui, |ui| {
        duas_pontas(
            ui,
            ALTURA_DO_BOTAO,
            |ui| {
                icone_solto(ui, Icone::Empresa, 26.0, cores(ui).texto);
                ui.add_space(4.0);
                dois_textos(ui, nome, 17.0, detalhe);
            },
            direita,
        )
    })
}

/// Aviso com ícone, dentro de um cartão.
pub fn faixa<R>(
    ui: &mut Ui,
    qual: Icone,
    cor: Color32,
    titulo: &str,
    detalhe: &str,
    direita: impl FnOnce(&mut Ui) -> R,
) -> R {
    moldura(ui)
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            duas_pontas(
                ui,
                ALTURA_DO_BOTAO,
                |ui| {
                    icone_solto(ui, qual, 20.0, cor);
                    ui.add_space(4.0);
                    dois_textos(ui, titulo, 14.5, detalhe);
                },
                direita,
            )
        })
        .inner
}

/// Cartões com um número grande cada.
pub fn numeros(ui: &mut Ui, itens: &[(usize, String)]) {
    const ESPACO: f32 = 12.0;
    let c = cores(ui);
    let quantos = itens.len() as f32;
    let cada = (ui.available_width() - ESPACO * (quantos - 1.0)) / quantos;
    let tamanho = vec2(ui.available_width(), 98.0);
    let (tudo, _) = ui.allocate_exact_size(tamanho, Sense::hover());
    for (i, (numero, nome)) in itens.iter().enumerate() {
        let canto = tudo.min + vec2((cada + ESPACO) * i as f32, 0.0);
        let onde = Rect::from_min_size(canto, vec2(cada, tamanho.y));
        ui.painter().rect(
            onde,
            RAIO,
            c.cartao,
            Stroke::new(1.0, c.borda),
            StrokeKind::Inside,
        );
        let mut dentro = ui.new_child(
            UiBuilder::new()
                .id_salt(("numero", i))
                .max_rect(onde.shrink2(vec2(20.0, 14.0))),
        );
        dentro.spacing_mut().item_spacing.y = 2.0;
        texto(&mut dentro, numero.to_string(), normal(38.0), c.texto);
        linha_cortada(&mut dentro, nome.clone(), normal(13.0), c.texto_secundario);
    }
}

#[derive(Clone, Copy)]
pub struct Coluna {
    pub titulo: &'static str,
    /// Parte da largura da tabela. As frações somam 1.
    pub fracao: f32,
    pub direita: bool,
}

pub const fn coluna(titulo: &'static str, fracao: f32) -> Coluna {
    Coluna {
        titulo,
        fracao,
        direita: false,
    }
}

pub const fn a_direita(titulo: &'static str, fracao: f32) -> Coluna {
    Coluna {
        titulo,
        fracao,
        direita: true,
    }
}

pub enum Celula {
    Nome(String),
    Texto(String),
    /// Letra de largura fixa.
    Mono(String),
    Situacao(Icone, Color32, String),
}

impl Celula {
    fn texto(&self) -> &str {
        match self {
            Celula::Nome(t) | Celula::Texto(t) | Celula::Mono(t) | Celula::Situacao(_, _, t) => t,
        }
    }
}

const ALTURA_DA_LINHA: f32 = 45.0;

/// Tabela num cartão. Devolve a linha clicada, se `clicavel`.
pub fn tabela(
    ui: &mut Ui,
    colunas: &[Coluna],
    quantas: usize,
    clicaveis: bool,
    celulas: impl Fn(usize) -> Vec<Celula>,
) -> Option<usize> {
    const MARGEM: f32 = 15.0;
    let c = cores(ui);
    let largura = ui.available_width();
    let altura = 40.0 + ALTURA_DA_LINHA * quantas as f32;
    let (tudo, resposta) = ui.allocate_exact_size(vec2(largura, altura), Sense::hover());
    // Próprio de cada tabela, para as linhas de duas na mesma tela não se confundirem.
    let id = resposta.id;
    ui.painter().rect(
        tudo,
        RAIO,
        c.cartao,
        Stroke::new(1.0, c.borda),
        StrokeKind::Inside,
    );
    let util = largura - 2.0 * MARGEM;
    let na_coluna = |linha: Rect| {
        let mut x = linha.min.x + MARGEM;
        colunas.iter().map(move |coluna| {
            let cada = util * coluna.fracao;
            let onde = Rect::from_min_size(pos2(x, linha.min.y), vec2(cada, linha.height()));
            x += cada;
            (coluna, onde)
        })
    };
    let escrever = |galley: Arc<Galley>, onde: Rect, direita: bool| {
        let x = if direita {
            onde.max.x - 24.0 - galley.size().x
        } else {
            onde.min.x
        };
        let y = onde.center().y - galley.size().y / 2.0;
        ui.painter().galley(pos2(x, y), galley, c.texto);
    };

    let titulo = Rect::from_min_size(tudo.min, vec2(largura, 40.0));
    for (coluna, onde) in na_coluna(titulo) {
        let sobra = onde.width() - 10.0;
        let galley = cortado(ui, coluna.titulo, normal(13.0), c.texto_secundario, sobra);
        escrever(galley, onde, coluna.direita);
    }

    let mut clicada = None;
    for i in 0..quantas {
        let canto = pos2(tudo.min.x, titulo.max.y + ALTURA_DA_LINHA * i as f32);
        let linha = Rect::from_min_size(canto, vec2(largura, ALTURA_DA_LINHA));
        // Num mês com centenas de notas, só desenha as que aparecem.
        if !ui.is_rect_visible(linha) {
            continue;
        }
        ui.painter()
            .hline(linha.x_range(), linha.min.y, Stroke::new(1.0, c.borda));
        let celulas = celulas(i);
        let nome = celulas
            .iter()
            .map(Celula::texto)
            .collect::<Vec<_>>()
            .join(", ");
        let sentido = if clicaveis {
            Sense::click()
        } else {
            Sense::hover()
        };
        let resposta = ui.interact(linha, id.with(("linha", i)), sentido);
        if clicaveis {
            descrever(&resposta, Role::Button, true, None, &nome);
            if resposta.hovered() {
                ui.painter()
                    .rect_filled(linha.shrink2(vec2(1.0, 1.0)), 0, c.elevado);
            }
            foco(ui, &resposta, linha.shrink(4.0), 6, c);
            if clicavel(resposta).clicked() {
                clicada = Some(i);
            }
        } else {
            descrever(&resposta, Role::Label, true, None, &nome);
        }
        for ((coluna, mut onde), celula) in na_coluna(linha).zip(celulas) {
            let recuo = if coluna.direita { 24.0 } else { 10.0 };
            let (letra, texto) = match celula {
                Celula::Nome(t) => (media(14.0), t),
                Celula::Texto(t) => (normal(14.0), t),
                Celula::Mono(t) => (mono(13.0), t),
                Celula::Situacao(qual, cor, t) => {
                    let centro = pos2(onde.min.x + 8.0, onde.center().y);
                    icone(ui.painter(), qual, centro, 14.0, cor);
                    onde.min.x += 24.0;
                    (normal(13.5), t)
                }
            };
            let galley = cortado(ui, texto, letra, c.texto, onde.width() - recuo);
            escrever(galley, onde, coluna.direita);
        }
    }
    clicada
}

pub fn divisor(ui: &mut Ui) {
    let (onde, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    let borda = Stroke::new(1.0, cores(ui).borda);
    ui.painter().hline(onde.x_range(), onde.center().y, borda);
}

/// Texto pequeno em cima de um campo.
pub fn rotulo(ui: &mut Ui, nome: &str) {
    let cor = cores(ui).texto_secundario;
    texto(ui, nome, normal(13.0), cor);
}

/// Texto de apoio no fim da tela.
pub fn nota_de_rodape(ui: &mut Ui, conteudo: impl Into<String>) {
    let cor = cores(ui).texto_secundario;
    texto(ui, conteudo, normal(13.0), cor);
}
