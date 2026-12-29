//! Percorre as telas como uma pessoa faria, com Windows e Portal de mentira.

mod ficticio;

use std::sync::Arc;
use std::time::{Duration, Instant};

use baixar_nfse::app::App;
use baixar_nfse::telas::Tela;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ficticio::Ficticio;

struct Pessoa {
    janela: Harness<'static, Option<App>>,
    servicos: Arc<Ficticio>,
    _pasta: tempfile::TempDir,
}

impl Pessoa {
    fn nova(ajustar: impl FnOnce(&mut Ficticio)) -> Self {
        let pasta = tempfile::tempdir().unwrap();
        let mut servicos = Ficticio::em(pasta.path());
        ajustar(&mut servicos);
        Self::abrir(Arc::new(servicos), pasta)
    }

    /// Fecha o programa e abre outra vez, com as mesmas pastas.
    fn reabrir(self) -> Self {
        Self::abrir(self.servicos, self._pasta)
    }

    fn abrir(servicos: Arc<Ficticio>, pasta: tempfile::TempDir) -> Self {
        let do_app = servicos.clone();
        let janela = Harness::builder()
            .with_size(egui::vec2(1200.0, 840.0))
            .build_ui_state(
                move |ui, app: &mut Option<App>| {
                    app.get_or_insert_with(|| App::com(ui.ctx(), do_app.clone()))
                        .desenhar(ui);
                },
                None,
            );
        Self {
            janela,
            servicos,
            _pasta: pasta,
        }
    }

    /// Já com a pasta principal escolhida.
    fn com_pasta(ajustar: impl FnOnce(&mut Ficticio)) -> Self {
        let mut pessoa = Self::nova(ajustar);
        pessoa.clicar("Escolher pasta");
        pessoa.ver("Salvar e começar");
        pessoa.ate("a pasta ser gravada", |p| {
            p.servicos.base.join("config.json").exists()
        });
        pessoa.clicar("Salvar e começar");
        pessoa
    }

    /// Já com a pasta principal e a empresa escolhidas.
    fn com_empresa(ajustar: impl FnOnce(&mut Ficticio)) -> Self {
        let mut pessoa = Self::com_pasta(ajustar);
        pessoa.clicar("Escolher empresa");
        pessoa.escolher_a_padaria();
        pessoa.ver("Trocar empresa");
        pessoa
    }

    fn ate(&mut self, o_que: &str, pronto: impl Fn(&Self) -> bool) {
        let limite = Instant::now() + Duration::from_secs(30);
        loop {
            self.janela.step();
            if pronto(self) {
                return;
            }
            assert!(Instant::now() < limite, "esperou demais por: {o_que}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn ver(&mut self, texto: &str) {
        let texto = texto.to_string();
        self.ate(&texto, |p| {
            p.janela
                .query_all_by_label_contains(&texto)
                .next()
                .is_some()
        });
    }

    fn clicar(&mut self, nome: &str) {
        // Desativado, o clique se perderia: pode estar esperando outra thread.
        self.ate(nome, |p| {
            let achado = p.janela.query_by_label(nome);
            achado.is_some_and(|no| !no.accesskit_node().is_disabled())
        });
        self.janela.get_by_label(nome).click();
        self.janela.step();
        self.janela.step();
    }

    /// Primeiro download da empresa, com a resposta de quantas filiais ela tem.
    fn baixar_com_filiais(&mut self, botao: &str, quantas: &str) {
        self.clicar(botao);
        self.ver("Quantas filiais a empresa tem?");
        self.janela.step();
        self.janela.event(egui::Event::Text(quantas.into()));
        self.clicar("Continuar");
    }

    /// Pela lista de empresas, já aberta.
    fn escolher_a_padaria(&mut self) {
        self.ver("Padaria Modelo Ltda, 99.999.001/0001-00, ");
        self.janela
            .get_by_label_contains("Padaria Modelo Ltda, 99.999.001/0001-00, ")
            .click();
        self.ate("a lista fechar", |p| {
            p.janela
                .query_by_label_contains("em ordem alfabética")
                .is_none()
        });
    }

    fn tela(&self) -> Tela {
        self.janela.state().as_ref().unwrap().tela
    }
}

#[test]
fn da_primeira_vez_ate_a_planilha() {
    let mut p = Pessoa::com_empresa(|_| {});
    p.baixar_com_filiais("Baixar XML e PDF", "0");
    p.ver("Download concluído");
    // Doze notas: a cada três, uma prestada.
    p.ver("notas de");
    p.ver("515, Tomada, Hotel Simulado Ltda");
    p.ver("Cancelada");
    let pdfs = contar(&p.servicos.principal(), "pdf");
    assert_eq!(pdfs, 12);

    p.clicar("Abrir pasta");
    p.ate("a pasta abrir", |p| {
        p.servicos.abertos.lock().unwrap().len() == 1
    });

    p.clicar("Conferir notas");
    p.ver("0 de 12 conferidas");
    p.clicar("Marcar como conferida");
    p.ver("1 de 12 conferidas");
    p.clicar("Conferidas");
    p.clicar("Desmarcar conferida");
    p.ver("0 de 12 conferidas");
    p.ver("Nenhuma nota aqui.");
    p.clicar("Todas");

    // A 512 é a que traz as contribuições somadas.
    p.ver("Tomada 5");
    let aberta = "Retenções da nota 512";
    while p.janela.query_by_label(aberta).is_none() {
        p.clicar("Próxima nota");
    }
    // A lista rola até a nota aberta.
    p.clicar("Contábil Amostra S/S, Tomada 512, R$ 1.450,00");
    p.ver("CSLL: R$ 14,50");
    p.ver("O programa separou pelas alíquotas");

    p.clicar("Comparar com o Domínio");
    p.clicar("Escolher relatório");
    p.ver("513, Oficina Exemplo Ltda, 890,00, 980,00, Valor diferente");
    p.ver("61, FRETE HIPOTETICO, não veio, 320,00, Só no Domínio");
    p.clicar("Exportar planilha");
    p.ate("a planilha abrir", |p| {
        p.servicos.abertos.lock().unwrap().len() == 2
    });

    // Só a 512 bateu. A 513 tem outro valor e continua para conferir.
    p.ver("A nota que bateu está marcada como conferida");
    p.clicar("Voltar às notas");
    p.ver("1 de 12 conferidas");
    p.clicar("Conferidas");
    p.ver("Retenções da nota 512");
    // Continua marcada depois de fechar o programa.
    let mut p = p.reabrir();
    p.clicar("Notas");
    p.ver("1 de 12 conferidas");
}

#[test]
fn segunda_consulta_na_mesma_hora_avisa_o_intervalo() {
    let mut p = Pessoa::com_empresa(|s| s.quantas = 1);
    p.clicar("XML");
    p.baixar_com_filiais("Baixar XML", "0");
    p.ver("XMLs salvos");
    assert_eq!(contar(&p.servicos.principal(), "pdf"), 0);
    p.clicar("Baixar outra empresa");
    p.escolher_a_padaria();
    p.ver("Últimos downloads");
    p.clicar("Baixar XML");
    p.ver("O Portal pede 1 hora de intervalo");
    // O PDF aparece mesmo sem ter sido salvo, e abre por uma cópia.
    p.clicar("Ver notas já baixadas");
    p.clicar("Abrir PDF");
    p.ate("o PDF abrir", |p| {
        p.servicos.abertos.lock().unwrap().len() == 1
    });
}

#[test]
fn filial_tem_a_sua_pasta_e_a_sua_lista() {
    let mut p = Pessoa::com_empresa(|s| {
        s.quantas = 3;
        s.da_filial = 2;
    });
    p.baixar_com_filiais("Baixar XML e PDF", "1");
    p.ver("Download concluído");
    let filial = "Padaria Modelo Ltda - 99999001000230";
    assert_eq!(contar(&p.servicos.principal().join(filial), "pdf"), 2);
    p.clicar("Filial 0002, 99.999.001/0002-30, 2, 0, 2");
    p.ver("Estabelecimento: Filial 0002");
    p.ver("0 de 2 conferidas");
    p.clicar("Estabelecimento: Filial 0002");
    p.clicar("Matriz, 99.999.001/0001-00");
    p.ver("Estabelecimento: Matriz");
    p.ver("0 de 3 conferidas");
}

#[test]
fn notas_ja_baixadas_sem_passar_por_baixar() {
    let mut p = Pessoa::com_empresa(|s| s.quantas = 3);
    p.baixar_com_filiais("Baixar XML e PDF", "0");
    p.ver("Download concluído");
    // Outra empresa, sem certificado neste computador, com um mês só.
    let outra = "Mercado Antigo - 99999005000100/2025-02/Tomadas";
    std::fs::create_dir_all(p.servicos.principal().join(outra)).unwrap();

    // Abre de novo: Notas mostra o último download sem escolher nada em Baixar.
    let mut p = p.reabrir();
    p.clicar("Notas");
    p.ver("Empresa: Padaria Modelo Ltda");
    p.ver("0 de 3 conferidas");
    p.clicar("Empresa: Padaria Modelo Ltda");
    p.ver("Padaria Modelo Ltda, 99.999.001/0001-00, Matriz");
    p.janela.step();
    p.janela.event(egui::Event::Text("mercado".into()));
    p.janela.step();
    p.janela.key_press(egui::Key::Enter);
    p.ver("Empresa: Mercado Antigo");
    p.ver("Competência: Fevereiro de 2025");
    p.ver("Nenhuma nota desta empresa e deste mês");

    // Mês novo na pasta da mesma empresa.
    let mes = "Mercado Antigo - 99999005000100/2025-03/Tomadas";
    std::fs::create_dir_all(p.servicos.principal().join(mes)).unwrap();
    p.clicar("Notas");
    p.clicar("Competência: Fevereiro de 2025");
    p.clicar("Março de 2025");
    p.ver("Competência: Março de 2025");
}

#[test]
fn matriz_e_filial_juntas_ou_uma_de_cada_vez() {
    let mut p = Pessoa::com_empresa(|s| s.tem_filial = true);
    p.clicar("Matriz e filiais");
    p.ver("Matriz, 99.999.001/0001-00");
    p.janela.step();
    p.janela
        .event(egui::Event::Text("99.999.002/0002-20".into()));
    p.clicar("Incluir");
    p.ver("Esse CNPJ é de outra empresa.");
    for _ in 0..18 {
        p.janela.key_press(egui::Key::Backspace);
    }
    p.janela.step();
    p.janela.event(egui::Event::Text("2".into()));
    p.clicar("Incluir");
    p.ver("Matriz e filiais, 2 CNPJs, Escolhido");
    p.clicar("Pronto");
    p.ver("Matriz e 1 filial, certificado válido até");
    p.baixar_com_filiais("Baixar XML e PDF", "3");
    p.ver("Download concluído");
    p.ver("1 das 3 filiais apareceu no Portal");
    // Doze da matriz e cinco da filial.
    p.ver("Matriz, 99.999.001/0001-00, 12, 4, 8");
    p.ver("Filial 0002, 99.999.001/0002-30, 5, 0, 5");
    let principal = p.servicos.principal();
    let da_filial = principal.join("Padaria Modelo Ltda - 99999001000230");
    assert_eq!(contar(&da_filial, "pdf"), 5);
    assert_eq!(contar(&principal, "pdf"), 17);

    // A filial fica na lista de empresas. Escolhida por lá, vai sozinha.
    p.clicar("Baixar outra empresa");
    p.ver("filial 0002, 99.999.001/0002-30, ");
    p.janela
        .get_by_label_contains("filial 0002, 99.999.001/0002-30, ")
        .click();
    p.ver("99.999.001/0002-30, certificado válido até");
    p.clicar("Matriz e filiais");
    p.clicar("Retirar filial 0002");
    p.clicar("Pronto");
    p.ver("99.999.001/0001-00, certificado válido até");
    p.clicar("Trocar empresa");
    p.ver("Padaria Modelo Ltda, 99.999.001/0001-00, ");
    let filial = p.janela.query_by_label_contains("99.999.001/0002-30");
    assert!(filial.is_none());
}

#[test]
fn filial_aparece_sem_ninguem_informar() {
    let mut p = Pessoa::com_empresa(|s| s.tem_filial = true);
    p.ver("Procura também as filiais no Portal.");
    p.clicar("Matriz e filiais");
    p.ver("Matriz e filiais, Procura no Portal, Escolhido");
    p.clicar("Pronto");
    p.baixar_com_filiais("Baixar XML e PDF", "duas");
    p.ver("Digite só o número, como 3.");
    p.clicar("Não sei");
    p.ver("Download concluído");
    p.ver("Matriz, 99.999.001/0001-00, 12, 4, 8");
    p.ver("Filial 0002, 99.999.001/0002-30, 5, 0, 5");

    // Da segunda vez já conhece a filial e não procura.
    p.clicar("Baixar outra empresa");
    p.escolher_a_padaria();
    p.ver("Matriz e 1 filial, certificado válido até");
    p.ver("Cada CNPJ vai para a sua pasta, dentro da pasta principal.");
    // Só a matriz.
    p.clicar("Matriz e filiais");
    p.clicar("Matriz, 99.999.001/0001-00, ");
    p.clicar("Pronto");
    p.ver("99.999.001/0001-00, certificado válido até");
}

#[test]
fn parar_volta_e_continua_depois() {
    let mut p = Pessoa::com_empresa(|s| s.demora = Duration::from_millis(300));
    p.baixar_com_filiais("Baixar XML e PDF", "0");
    p.clicar("Parar");
    p.ver("Download interrompido");
    assert_eq!(p.tela(), Tela::Baixar);
    p.clicar("Baixar XML e PDF");
    p.ver("Download concluído");
}

#[test]
fn quem_esta_em_outra_tela_nao_e_interrompido() {
    let mut p = Pessoa::com_empresa(|s| s.demora = Duration::from_millis(100));
    p.baixar_com_filiais("Baixar XML e PDF", "0");
    p.clicar("Certificados");
    p.ver("Vence em 18 dias");
    p.ate("os PDFs", |p| contar(&p.servicos.principal(), "pdf") == 12);
    std::thread::sleep(Duration::from_millis(300));
    p.janela.step();
    assert_eq!(p.tela(), Tela::Certificados);
    p.clicar("Baixar");
    p.ver("Download concluído");
}

#[test]
fn importacao_confere_a_senha_e_mostra_a_empresa() {
    let mut p = Pessoa::nova(|_| {});
    p.clicar("Certificados");
    p.clicar("Importar .pfx");
    p.clicar("Escolher");
    p.ver("oficina-exemplo.pfx");
    p.ate("o foco na senha", |p| {
        p.janela.ctx.memory(|m| m.focused().is_some())
    });
    p.janela.event(egui::Event::Text("errada".into()));
    p.clicar("Continuar");
    p.ver("A senha do certificado não confere.");
    p.clicar("Cancelar");

    p.clicar("Importar .pfx");
    p.clicar("Escolher");
    p.ver("oficina-exemplo.pfx");
    p.janela.step();
    p.janela.event(egui::Event::Text(ficticio::SENHA.into()));
    p.clicar("Continuar");
    p.ver("99.999.002/0001-00, válido até");
    p.clicar("Importar");
    p.ate("a janela fechar", |p| {
        p.janela.query_by_label("Importar certificado").is_none()
    });
}

#[test]
fn lista_de_empresas_em_ordem_alfabetica_e_com_busca() {
    let mut p = Pessoa::com_pasta(|_| {});
    p.clicar("Escolher empresa");
    p.ver("Padaria Modelo Ltda, ");
    let altura = |p: &Pessoa, nome: &str| p.janela.get_by_label_contains(nome).rect().min.y;
    let clinica = altura(&p, "Clínica Fictícia S/S, ");
    let oficina = altura(&p, "Oficina Exemplo Ltda, ");
    let padaria = altura(&p, "Padaria Modelo Ltda, ");
    assert!(clinica < oficina && oficina < padaria);
    // O certificado dela venceu.
    assert!(
        p.janela
            .query_by_label_contains("Transportes Teste ME, ")
            .is_none()
    );

    // Na menor janela permitida, o botão ainda aparece.
    p.janela.set_size(egui::vec2(900.0, 640.0));
    p.janela.step();
    p.janela.step();
    assert!(p.janela.get_by_label("Cancelar").rect().max.y < 640.0);

    p.janela.event(egui::Event::Text("clinica".into()));
    p.ate("a busca", |p| {
        p.janela
            .query_by_label_contains("Padaria Modelo Ltda, ")
            .is_none()
    });
    p.janela.key_press(egui::Key::Enter);
    p.ver("99.999.003/0001-00, certificado válido até");
}

fn contar(pasta: &std::path::Path, extensao: &str) -> usize {
    let Ok(itens) = std::fs::read_dir(pasta) else {
        return 0;
    };
    itens
        .flatten()
        .map(|item| {
            let caminho = item.path();
            if caminho.is_dir() {
                contar(&caminho, extensao)
            } else {
                usize::from(caminho.extension().is_some_and(|e| e == extensao))
            }
        })
        .sum()
}
