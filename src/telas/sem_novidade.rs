//! Portal sem nota nova e a hora em que libera outra consulta. Imagem:
//! `08-nenhuma-nota-nova.png`.

use chrono::TimeDelta;
use eframe::egui::Ui;

use super::baixar::detalhe_do;
use super::pecas::{Botao, Icone, cabecalho, cartao, cartao_da_empresa, icone_solto, texto};
use crate::app::App;
use crate::baixador::Fim;
use crate::telas::Tela;
use crate::tema::{cores, media, normal};

pub fn mostrar(app: &mut App, ui: &mut Ui) {
    let Some(concluido) = &app.resultado else {
        return;
    };
    let Fim::NenhumaNotaNova { liberado_em } = &concluido.fim else {
        return;
    };
    let c = cores(ui);
    cabecalho(
        ui,
        "Nenhuma nota nova",
        &concluido.pedido.competencia.titulo(),
        |_| {},
    );
    let certificado = &concluido.certificado;
    let trocar = cartao_da_empresa(
        ui,
        &certificado.pessoa().nome_com_filial(),
        &detalhe_do(certificado, concluido.outros.len()),
        |ui| Botao::novo("Trocar empresa").mostrar(ui),
    );
    ui.add_space(20.0);

    let (mut ver, mut outra) = (false, false);
    cartao(ui, |ui| {
        ui.add_space(12.0);
        ui.horizontal_top(|ui| {
            ui.add_space(14.0);
            icone_solto(ui, Icone::Relogio, 34.0, c.texto);
            ui.add_space(18.0);
            ui.vertical(|ui| {
                ui.set_max_width(560.0);
                ui.spacing_mut().item_spacing.y = 12.0;
                texto(
                    ui,
                    "O Portal pede 1 hora de intervalo",
                    media(23.0),
                    c.texto,
                );
                let explicacao = format!(
                    "A última consulta desta empresa, às {}, não trouxe nota nova. O Portal \
                     libera outra a partir das {}.",
                    (*liberado_em - TimeDelta::hours(1)).format("%H:%M"),
                    liberado_em.format("%H:%M")
                );
                texto(ui, explicacao, normal(14.5), c.texto);
                let falta =
                    "Falta uma nota? A prefeitura pode ainda não ter enviado ao Portal Nacional.";
                texto(ui, falta, normal(13.5), c.texto_secundario);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ver = Botao::novo("Ver notas já baixadas").principal().mostrar(ui);
                    outra = Botao::novo("Consultar outra empresa").mostrar(ui);
                });
            });
        });
        ui.add_space(12.0);
    });

    if ver {
        app.ir_para(ui.ctx(), Tela::Notas);
    } else if trocar || outra {
        app.nova_escolha();
        app.trocar_empresa(ui.ctx());
    }
}
