//! PDF, retenções e marcação de conferida. Imagem: `09-notas-baixadas.png`.

use eframe::egui::{
    Align, Color32, Key, Layout, Rect, Role, ScrollArea, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, UiBuilder, pos2, vec2,
};

use super::baixadas;
use super::pecas::{
    ALTURA_DO_BOTAO, Botao, Icone, botao_de_icone, cabecalho, clicavel, cortado, descrever,
    divisor, foco, icone, moldura, nota_de_rodape, segmentos, texto,
};
use super::resultado::nome_do_tipo;
use crate::acervo::Guardada;
use crate::app::{App, Vista};
use crate::imagem;
use crate::modelo::{Centavos, Situacao};
use crate::retencoes::{self, Contribuicoes};
use crate::tarefa::{Tarefa, terminou};
use crate::telas::Tela;
use crate::tema::{cores, media, mono, normal};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Filtro {
    #[default]
    Todas,
    Faltam,
    Conferidas,
}

impl Filtro {
    fn inclui(self, nota: &Guardada) -> bool {
        match self {
            Filtro::Todas => true,
            Filtro::Faltam => !nota.conferida,
            Filtro::Conferidas => nota.conferida,
        }
    }
}

/// O que está escolhido na tela e o PDF que está sendo mostrado.
#[derive(Default)]
pub struct Visor {
    vista: Option<Vista>,
    filtro: Filtro,
    /// Chave da nota aberta. Pela chave, a escolha sobrevive a uma nova leitura da lista.
    aberta: Option<String>,
    pdf: Pdf,
    rolar: bool,
}

#[derive(Default)]
struct Pdf {
    /// Nota e situação de que é a imagem: nota cancelada depois muda o PDF.
    de: Option<(String, Situacao)>,
    desenhando: Option<Tarefa<eframe::egui::ColorImage>>,
    imagem: Option<TextureHandle>,
    erro: Option<String>,
}

impl Visor {
    /// As notas lidas são desta empresa e deste mês.
    pub fn e_de(&self, vista: &Vista) -> bool {
        self.vista.as_ref() == Some(vista)
    }

    /// Verdadeiro se a empresa ou o mês mudou, e então recomeça.
    pub fn mudou_de(&mut self, vista: &Vista) -> bool {
        if self.vista.as_ref() == Some(vista) {
            return false;
        }
        *self = Self {
            vista: Some(vista.clone()),
            ..Default::default()
        };
        true
    }
}

pub fn mostrar(app: &mut App, ui: &mut Ui) {
    let tem = !app.notas.is_empty();
    let detalhe = "Escolha a empresa, a filial e o mês entre os que já foram baixados.";
    let comparar = cabecalho(ui, "Notas baixadas", detalhe, |ui| {
        tem && Botao::novo("Comparar com o Domínio").mostrar(ui)
    });
    if comparar {
        app.aviso = None;
        app.tela = Tela::Comparar;
        return;
    }
    if app.vista.is_none() && !app.tem_baixadas() {
        if app.lendo_notas() {
            nota_de_rodape(ui, "Lendo as notas.");
            return;
        }
        nota_de_rodape(ui, "Nenhuma nota foi baixada ainda.");
        ui.add_space(12.0);
        if Botao::novo("Ir para Baixar").principal().mostrar(ui) {
            app.ir_para(ui.ctx(), Tela::Baixar);
        }
        return;
    }
    baixadas::campos(app, ui);
    ui.add_space(16.0);
    if app.vista.is_none() {
        nota_de_rodape(ui, "Escolha uma empresa para ver as notas.");
        return;
    }

    // As que ficaram só na pasta de controle não foram pedidas pela pessoa.
    let na_pasta: Vec<usize> = (0..app.notas.len())
        .filter(|&i| app.notas[i].na_pasta)
        .collect();
    if na_pasta.is_empty() {
        let recado = if app.lendo_notas() {
            "Lendo as notas."
        } else {
            "Nenhuma nota desta empresa e deste mês foi baixada ainda."
        };
        nota_de_rodape(ui, recado);
        return;
    }
    let filtro = app.visor.filtro;
    let visiveis: Vec<usize> = na_pasta
        .iter()
        .copied()
        .filter(|&i| filtro.inclui(&app.notas[i]))
        .collect();
    let aberta = escolhida(app, &visiveis);

    const ESPACO: f32 = 20.0;
    let tudo = ui.available_rect_before_wrap();
    let da_lista = (tudo.width() * 0.394).min(520.0);
    let esquerda = Rect::from_min_size(tudo.min, vec2(da_lista, tudo.height()));
    let direita = Rect::from_min_max(pos2(esquerda.max.x + ESPACO, tudo.min.y), tudo.max);
    ui.advance_cursor_after_rect(tudo);

    let mut lado = ui.new_child(UiBuilder::new().id_salt("lista").max_rect(esquerda));
    coluna_da_lista(app, &mut lado, &na_pasta, &visiveis, aberta);
    if let Some(aberta) = aberta {
        let mut lado = ui.new_child(UiBuilder::new().id_salt("pdf").max_rect(direita));
        coluna_do_pdf(app, &mut lado, &visiveis, aberta);
    }
}

/// Nota aberta. Se ela saiu do filtro ou ainda não há nenhuma, abre a primeira.
fn escolhida(app: &mut App, visiveis: &[usize]) -> Option<usize> {
    let atual = app.visor.aberta.as_deref();
    let achada = visiveis
        .iter()
        .copied()
        .find(|&i| Some(app.notas[i].nota.chave.as_str()) == atual)
        .or_else(|| visiveis.first().copied());
    app.visor.aberta = achada.map(|i| app.notas[i].nota.chave.clone());
    achada
}

fn abrir(app: &mut App, indice: usize) {
    app.visor.aberta = Some(app.notas[indice].nota.chave.clone());
    app.visor.rolar = true;
}

fn coluna_da_lista(
    app: &mut App,
    ui: &mut Ui,
    na_pasta: &[usize],
    visiveis: &[usize],
    aberta: Option<usize>,
) {
    const ESPACO: f32 = 16.0;
    let retencoes = aberta.map(|i| Retidas::da(&app.notas[i]));
    let das_retencoes = retencoes.as_ref().map_or(0.0, |r| r.altura() + ESPACO);
    let da_lista = (ui.available_height() - das_retencoes).max(220.0);
    ScrollArea::vertical().id_salt("lado").show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let largura = ui.available_width();
        moldura(ui).inner_margin(12).show(ui, |ui| {
            ui.set_width(largura - 24.0);
            ui.set_height(da_lista - 26.0);
            let opcoes = [
                ("Todas", Filtro::Todas),
                ("Faltam", Filtro::Faltam),
                ("Conferidas", Filtro::Conferidas),
            ];
            segmentos(ui, ui.available_width(), &opcoes, &mut app.visor.filtro);
            ui.add_space(8.0);
            const RODAPE: f32 = 30.0;
            ScrollArea::vertical()
                .id_salt("notas")
                .max_height(ui.available_height() - RODAPE)
                .auto_shrink(false)
                .show(ui, |ui| {
                    if visiveis.is_empty() {
                        ui.add_space(12.0);
                        nota_de_rodape(ui, "Nenhuma nota aqui.");
                    }
                    for &i in visiveis {
                        linha(app, ui, i, aberta == Some(i));
                    }
                });
            app.visor.rolar = false;
            let conferidas = na_pasta.iter().filter(|&&i| app.notas[i].conferida).count();
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                nota_de_rodape(
                    ui,
                    format!("  {conferidas} de {} conferidas", na_pasta.len()),
                );
            });
        });
        if let Some(retencoes) = retencoes {
            ui.add_space(ESPACO);
            retencoes.mostrar(ui, largura);
        }
    });
}

fn linha(app: &mut App, ui: &mut Ui, indice: usize, aberta: bool) {
    let c = cores(ui);
    let tamanho = vec2(ui.available_width(), 62.0);
    let (onde, resposta) = ui.allocate_exact_size(tamanho, Sense::click());
    if aberta && app.visor.rolar {
        resposta.scroll_to_me(None);
    }
    if !ui.is_rect_visible(onde) {
        return;
    }
    let guardada = &app.notas[indice];
    let nota = &guardada.nota;
    let nome = guardada.outra_parte();
    let detalhe = format!(
        "{} {}, R$ {}",
        nome_do_tipo(guardada.tipo),
        nota.numero,
        nota.valor_servico
    );
    descrever(
        &resposta,
        Role::Button,
        true,
        Some(aberta),
        &format!("{nome}, {detalhe}"),
    );
    if aberta {
        ui.painter()
            .rect_filled(onde.shrink2(vec2(0.0, 1.0)), 10, c.elevado);
    } else if resposta.hovered() {
        let fundo = c.elevado.gamma_multiply(0.5);
        ui.painter()
            .rect_filled(onde.shrink2(vec2(0.0, 1.0)), 10, fundo);
    }
    foco(ui, &resposta, onde.shrink(3.0), 8, c);

    // Cancelada importa mais do que conferida para quem está olhando a lista.
    let estado = match (nota.situacao, guardada.conferida) {
        (Situacao::Cancelada, _) => Some((Icone::Alerta, c.erro, "Cancelada")),
        (Situacao::Substituida, _) => Some((Icone::Alerta, c.erro, "Substituída")),
        (Situacao::Normal, true) => Some((Icone::Certo, c.destaque, "Conferida")),
        (Situacao::Normal, false) => None,
    };
    let mut fim = onde.max.x - 12.0;
    if let Some((qual, cor, rotulo)) = estado {
        let galley = ui
            .painter()
            .layout_no_wrap(rotulo.into(), normal(13.0), c.texto);
        fim -= galley.size().x;
        let y = onde.center().y - galley.size().y / 2.0;
        ui.painter().galley(pos2(fim, y), galley, c.texto);
        fim -= 16.0;
        icone(ui.painter(), qual, pos2(fim, onde.center().y), 14.0, cor);
        fim -= 18.0;
    }
    let x = onde.min.x + 12.0;
    let de_cima = cortado(ui, nome, media(14.0), c.texto, fim - x);
    let de_baixo = cortado(ui, detalhe, normal(13.0), c.texto_secundario, fim - x);
    let y = onde.center().y;
    let altura = de_cima.size().y;
    ui.painter()
        .galley(pos2(x, y - altura - 1.0), de_cima, c.texto);
    ui.painter().galley(pos2(x, y + 2.0), de_baixo, c.texto);
    if clicavel(resposta).clicked() {
        app.visor.aberta = Some(app.notas[indice].nota.chave.clone());
    }
}

/// Linhas do cartão de retenções. `None` no valor é um traço.
struct Retidas {
    numero: String,
    linhas: Vec<(&'static str, Option<Centavos>)>,
    aviso: Option<String>,
}

impl Retidas {
    const LINHA: f32 = 34.0;
    const TITULO: f32 = 44.0;
    const AVISO: f32 = 44.0;

    fn da(guardada: &Guardada) -> Self {
        let nota = &guardada.nota;
        let retencoes = retencoes::da_nota(nota);
        let mut linhas = vec![
            ("ISS", retencoes.iss),
            ("IRRF", retencoes.irrf),
            ("INSS", retencoes.inss),
        ];
        let mut aviso = None;
        match retencoes.contribuicoes {
            Contribuicoes::Nenhuma => {
                linhas.extend([("CSLL", None), ("PIS", None), ("Cofins", None)]);
            }
            Contribuicoes::Separadas {
                csll,
                pis,
                cofins,
                calculadas,
            } => {
                linhas.extend([("CSLL", csll), ("PIS", pis), ("Cofins", cofins)]);
                if calculadas {
                    let partes = [
                        ("CSLL", "1%", csll),
                        ("PIS", "0,65%", pis),
                        ("Cofins", "3%", cofins),
                    ];
                    let presentes = partes.iter().filter(|p| p.2.is_some());
                    let nomes = juntar(presentes.clone().map(|p| p.0).collect());
                    let aliquotas = juntar(presentes.map(|p| p.1).collect());
                    let soma = nota.federais.ret_csll.unwrap_or_default();
                    aviso = Some(format!(
                        "{nomes} vieram somados no XML (R$ {soma}). O programa separou pelas \
                         alíquotas de {aliquotas}."
                    ));
                }
            }
            Contribuicoes::Somadas(soma) => {
                linhas.push(("Contribuições somadas", Some(soma)));
                aviso = Some(
                    "O XML trouxe só a soma, e ela não bate com as alíquotas. Por isso o \
                     programa não separou."
                        .into(),
                );
            }
        }
        linhas.push(("Total", retencoes.total));
        Self {
            numero: nota.numero.clone(),
            linhas,
            aviso,
        }
    }

    fn altura(&self) -> f32 {
        let aviso = if self.aviso.is_some() {
            Self::AVISO + 6.0
        } else {
            0.0
        };
        Self::TITULO + Self::LINHA * self.linhas.len() as f32 + aviso + 14.0
    }

    fn mostrar(self, ui: &mut Ui, largura: f32) {
        let c = cores(ui);
        let altura = self.altura();
        let (onde, _) = ui.allocate_exact_size(vec2(largura, altura), Sense::hover());
        ui.painter().add(moldura(ui).paint(onde));
        let dentro = onde.shrink2(vec2(20.0, 8.0));
        let mut ui = ui.new_child(UiBuilder::new().id_salt("retencoes").max_rect(dentro));
        ui.spacing_mut().item_spacing.y = 0.0;
        let titulo = format!("Retenções da nota {}", self.numero);
        let galley = cortado(&ui, titulo, media(16.0), c.texto, dentro.width());
        ui.add_space(6.0);
        ui.label(galley);
        ui.add_space((dentro.min.y + Self::TITULO - 8.0 - ui.cursor().min.y).max(0.0));
        let ultima = self.linhas.len() - 1;
        for (i, (nome, valor)) in self.linhas.into_iter().enumerate() {
            let tamanho = vec2(ui.available_width(), Self::LINHA);
            let (linha, resposta) = ui.allocate_exact_size(tamanho, Sense::hover());
            let valor = valor.map_or("-".to_string(), |v| format!("R$ {v}"));
            descrever(
                &resposta,
                Role::Label,
                true,
                None,
                &format!("{nome}: {valor}"),
            );
            ui.painter()
                .hline(linha.x_range(), linha.min.y, Stroke::new(1.0, c.borda));
            let letra = if i == ultima {
                media(14.0)
            } else {
                normal(14.0)
            };
            let pincel = ui.painter();
            let nome = pincel.layout_no_wrap(nome.into(), letra, c.texto);
            let valor = pincel.layout_no_wrap(valor, mono(13.5), c.texto);
            let y = |altura: f32| linha.center().y - altura / 2.0;
            let fim = linha.max.x - valor.size().x;
            pincel.galley(pos2(linha.min.x, y(nome.size().y)), nome, c.texto);
            pincel.galley(pos2(fim, y(valor.size().y)), valor, c.texto);
        }
        if let Some(aviso) = self.aviso {
            divisor(&mut ui);
            ui.add_space(5.0);
            texto(&mut ui, aviso, normal(12.5), c.texto_secundario);
        }
    }
}

/// `CSLL, PIS e Cofins`.
fn juntar(partes: Vec<&str>) -> String {
    match partes.split_last() {
        Some((ultima, outras)) if !outras.is_empty() => {
            format!("{} e {ultima}", outras.join(", "))
        }
        _ => partes.concat(),
    }
}

fn coluna_do_pdf(app: &mut App, ui: &mut Ui, visiveis: &[usize], aberta: usize) {
    let posicao = visiveis.iter().position(|&i| i == aberta).unwrap_or(0);
    let anterior = posicao.checked_sub(1).map(|p| visiveis[p]);
    let seguinte = visiveis.get(posicao + 1).copied();
    let conferida = app.notas[aberta].conferida;
    let livre = !app.ocupado();

    let mut ir = None;
    let linha = vec2(ui.available_width(), ALTURA_DO_BOTAO);
    ui.allocate_ui_with_layout(linha, Layout::left_to_right(Align::Center), |ui| {
        if botao_de_icone(ui, Icone::Esquerda, "Nota anterior", anterior.is_some()) {
            ir = anterior;
        }
        if botao_de_icone(ui, Icone::Direita, "Próxima nota", seguinte.is_some()) {
            ir = seguinte;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let marcar = if conferida {
                Botao::novo("Desmarcar conferida")
            } else {
                Botao::novo("Marcar como conferida").principal()
            };
            if marcar.mostrar(ui) {
                app.marcar_conferida(aberta);
                // Marcou: segue para a próxima, que é o que a pessoa faria.
                if !conferida && app.notas[aberta].conferida {
                    ir = seguinte.or(ir);
                }
            }
            if Botao::novo("Abrir PDF").ativo(livre).mostrar(ui) {
                app.abrir_pdf(ui.ctx(), aberta);
            }
        });
    });
    let sem_foco = ui.memory(|m| m.focused().is_none());
    if sem_foco {
        if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
            ir = seguinte;
        } else if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
            ir = anterior;
        }
    }
    ui.add_space(8.0);
    preparar_pdf(app, ui, aberta);
    pagina(&app.visor.pdf, ui);
    if let Some(indice) = ir {
        abrir(app, indice);
    }
}

fn preparar_pdf(app: &mut App, ui: &Ui, aberta: usize) {
    let guardada = &app.notas[aberta];
    let pdf = &mut app.visor.pdf;
    let nota = &guardada.nota;
    let de = Some((nota.chave.clone(), nota.situacao));
    if pdf.de != de {
        let (xml, situacao) = (guardada.xml.clone(), nota.situacao);
        let maior_lado = ui.input(|i| i.max_texture_side);
        *pdf = Pdf {
            de,
            desenhando: Some(Tarefa::nova(ui.ctx(), move || {
                imagem::da_nota(&xml, situacao, maior_lado)
            })),
            ..Default::default()
        };
    }
    match terminou(&mut pdf.desenhando) {
        Some(Ok(desenho)) => {
            // Reduzida na tela, a letra pequena só fica lisa com as versões intermediárias.
            let opcoes = TextureOptions {
                mipmap_mode: Some(eframe::egui::TextureFilter::Linear),
                ..TextureOptions::LINEAR
            };
            pdf.imagem = Some(ui.ctx().load_texture("pdf da nota", desenho, opcoes));
        }
        Some(Err(e)) => pdf.erro = Some(e.to_string()),
        None => {}
    }
}

/// A folha branca, na largura da coluna.
fn pagina(pdf: &Pdf, ui: &mut Ui) {
    ScrollArea::vertical()
        // Cada nota começa do alto da página.
        .id_salt(("pagina", &pdf.de.as_ref().map(|d| &d.0)))
        .auto_shrink(false)
        .show(ui, |ui| {
            let largura = ui.available_width();
            let proporcao = pdf.imagem.as_ref().map_or(297.0 / 210.0, |i| {
                let tamanho = i.resolution_vec2();
                tamanho.y / tamanho.x
            });
            let tamanho = vec2(largura, largura * proporcao);
            let (folha, resposta) = ui.allocate_exact_size(tamanho, Sense::hover());
            descrever(&resposta, Role::Image, true, None, "PDF da nota");
            ui.painter().rect_filled(folha, 4, Color32::WHITE);
            if let Some(imagem) = &pdf.imagem {
                let inteira = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter()
                    .image(imagem.id(), folha, inteira, Color32::WHITE);
            } else {
                let recado = pdf.erro.as_deref().unwrap_or("Montando o PDF");
                ui.painter().text(
                    pos2(folha.center().x, folha.min.y + 80.0),
                    eframe::egui::Align2::CENTER_CENTER,
                    recado,
                    normal(14.5),
                    Color32::from_gray(90),
                );
            }
        });
}
