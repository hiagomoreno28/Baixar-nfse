use std::cell::{Cell, RefCell};
use std::sync::mpsc;

use super::*;
use crate::modelo::Documento;

const NOTA: &str = include_str!("../../tests/exemplos/nota.xml");
const CANCELAMENTO: &str = include_str!("../../tests/exemplos/cancelamento.xml");
const CHAVE: &str = "99999991299999006000100000000000051226110000005120";

const NOVEMBRO: Competencia = Competencia { ano: 2026, mes: 11 };

/// Devolve até 2 documentos por consulta e falha nas vezes marcadas.
struct PortalFalso {
    documentos: RefCell<Vec<DocumentoBaixado>>,
    falhas: Cell<u32>,
    consultas: Cell<u32>,
}

impl Portal for PortalFalso {
    fn intervalo(&self) -> Duration {
        Duration::ZERO
    }

    fn consultar(&self, _: &Documento, nsu: u64) -> Resultado<Vec<DocumentoBaixado>> {
        self.consultas.set(self.consultas.get() + 1);
        if self.falhas.get() > 0 {
            self.falhas.set(self.falhas.get() - 1);
            return Err(Erro::PortalForaDoAr);
        }
        let documentos = self.documentos.borrow();
        let novos = documentos.iter().filter(|d| d.nsu >= nsu);
        Ok(novos.take(2).cloned().collect())
    }
}

/// Chave com o final trocado, para haver notas diferentes.
fn chave(fim: u32) -> String {
    format!("{}{fim:03}", &CHAVE[..47])
}

fn nota(nsu: u64, fim: u32, competencia: &str) -> DocumentoBaixado {
    let xml = NOTA
        .replace(CHAVE, &chave(fim))
        .replace("2026-11-30", competencia);
    DocumentoBaixado {
        nsu,
        chave: chave(fim),
        tipo: TipoDocumento::Nota,
        xml: xml.into_bytes(),
    }
}

fn cancelamento(nsu: u64, fim: u32) -> DocumentoBaixado {
    DocumentoBaixado {
        nsu,
        chave: chave(fim),
        tipo: TipoDocumento::Evento("CANCELAMENTO".into()),
        xml: CANCELAMENTO.replace(CHAVE, &chave(fim)).into_bytes(),
    }
}

struct Cenario {
    principal: tempfile::TempDir,
    portal: PortalFalso,
    pedido: Pedido,
    parar: AtomicBool,
    pdf_falha: Cell<bool>,
}

impl Cenario {
    fn novo(documentos: Vec<DocumentoBaixado>) -> Self {
        let principal = tempfile::tempdir().unwrap();
        Self {
            pedido: Pedido {
                pasta_principal: principal.path().into(),
                empresa: Pessoa {
                    documento: Documento("99999001000100".into()),
                    nome: "Padaria Modelo Ltda".into(),
                },
                competencia: NOVEMBRO,
                notas: FiltroNotas::Ambas,
                arquivos: Arquivos::XmlEPdf,
                procurar_filiais: Procurar::Nao,
            },
            principal,
            portal: PortalFalso {
                documentos: RefCell::new(documentos),
                falhas: Cell::new(0),
                consultas: Cell::new(0),
            },
            parar: AtomicBool::new(false),
            pdf_falha: Cell::new(false),
        }
    }

    fn baixar(&self) -> Resultado<Fim> {
        self.baixar_com_outros(&[])
    }

    fn baixar_com_outros(&self, outros: &[Outro]) -> Resultado<Fim> {
        let meios = Meios {
            gerar_pdf: &|_, situacao| {
                if self.pdf_falha.get() {
                    return Err(Erro::PdfNaoGerado);
                }
                Ok(format!("{situacao:?}").into_bytes())
            },
            espera: Duration::ZERO,
        };
        let (envia, _recebe) = mpsc::channel();
        baixar_com(
            &meios,
            &self.portal,
            &self.pedido,
            outros,
            &envia,
            &self.parar,
        )
    }

    fn controle(&self) -> Controle {
        controle::carregar(self.principal.path(), &self.pedido.empresa.documento).unwrap()
    }

    /// Como se a última consulta tivesse sido há mais de 1 hora.
    fn passar_uma_hora(&self) {
        let mut controle = self.controle();
        controle.sem_novidade_em = Some(Local::now() - TimeDelta::minutes(61));
        controle::salvar(
            self.principal.path(),
            &self.pedido.empresa.documento,
            &controle,
        )
        .unwrap();
    }

    fn tomadas(&self, mes: &str) -> PathBuf {
        self.principal
            .path()
            .join("Padaria Modelo Ltda - 99999001000100")
            .join(mes)
            .join("Tomadas")
    }

    fn arquivos(&self, mes: &str) -> Vec<String> {
        let Ok(itens) = fs::read_dir(self.tomadas(mes)) else {
            return vec![];
        };
        let mut nomes: Vec<_> = itens
            .map(|i| i.unwrap().file_name().into_string().unwrap())
            .collect();
        nomes.sort();
        nomes
    }
}

/// Notas, chaves sem PDF, outros meses e não organizados.
type Conclusao = (Vec<Nota>, Vec<String>, Vec<(Competencia, usize)>, usize);

fn concluido(fim: Resultado<Fim>) -> Conclusao {
    match fim.unwrap() {
        Fim::Concluido {
            notas,
            chaves_sem_pdf,
            outros_meses,
            nao_organizados,
            ..
        } => (notas, chaves_sem_pdf, outros_meses, nao_organizados),
        outro => panic!("esperava Concluido, veio {outro:?}"),
    }
}

#[test]
fn separa_por_mes_e_nao_repete_nome() {
    let c = Cenario::novo(vec![
        nota(1, 1, "2026-11-30"),
        nota(2, 2, "2026-11-30"),
        nota(5, 3, "2026-10-31"),
    ]);
    let (notas, sem_pdf, outros, _) = concluido(c.baixar());
    assert_eq!(notas.len(), 2);
    assert!(sem_pdf.is_empty());
    assert_eq!(outros, [(Competencia { ano: 2026, mes: 10 }, 1)]);
    let sufixo = &chave(2)[42..];
    let base = "NFSe 512 - Contábil Amostra S-S";
    assert_eq!(
        c.arquivos("2026-11"),
        [
            format!("{base} - {sufixo}.pdf"),
            format!("{base} - {sufixo}.xml"),
            format!("{base}.pdf"),
            format!("{base}.xml"),
        ]
    );
    assert_eq!(c.arquivos("2026-10").len(), 2);
    assert_eq!(c.controle().ultimo_nsu, 5);
    assert!(c.controle().pendentes.is_empty());
}

#[test]
fn baixar_de_novo_nao_duplica_e_respeita_uma_hora() {
    let c = Cenario::novo(vec![nota(1, 1, "2026-11-30"), nota(2, 2, "2026-11-30")]);
    concluido(c.baixar());
    let (antes, consultas) = (c.arquivos("2026-11"), c.portal.consultas.get());

    assert!(matches!(c.baixar(), Ok(Fim::NenhumaNotaNova { .. })));
    assert_eq!(c.portal.consultas.get(), consultas);

    c.passar_uma_hora();
    assert!(matches!(c.baixar(), Ok(Fim::NenhumaNotaNova { .. })));
    assert_eq!(c.portal.consultas.get(), consultas + 1);
    assert_eq!(c.arquivos("2026-11"), antes);
}

#[test]
fn arquivo_apagado_volta_sem_consultar_o_portal() {
    let c = Cenario::novo(vec![nota(1, 1, "2026-11-30")]);
    concluido(c.baixar());
    fs::remove_dir_all(c.tomadas("2026-11")).unwrap();
    let consultas = c.portal.consultas.get();
    assert_eq!(concluido(c.baixar()).0.len(), 1);
    assert_eq!(c.arquivos("2026-11").len(), 2);
    assert_eq!(c.portal.consultas.get(), consultas);
}

#[test]
fn escolha_de_tipo_e_de_arquivos() {
    let mut c = Cenario::novo(vec![nota(1, 1, "2026-11-30")]);
    c.pedido.notas = FiltroNotas::Prestadas;
    assert!(concluido(c.baixar()).0.is_empty());
    assert!(c.arquivos("2026-11").is_empty());

    c.pedido.notas = FiltroNotas::Tomadas;
    c.pedido.arquivos = Arquivos::Pdf;
    concluido(c.baixar());
    assert_eq!(
        c.arquivos("2026-11"),
        ["NFSe 512 - Contábil Amostra S-S.pdf"]
    );

    c.pedido.arquivos = Arquivos::Xml;
    concluido(c.baixar());
    assert_eq!(c.arquivos("2026-11").len(), 2);
}

#[test]
fn cancelamento_posterior_refaz_o_pdf() {
    let c = Cenario::novo(vec![nota(1, 1, "2026-10-31")]);
    concluido(c.baixar());
    let pdf = c
        .tomadas("2026-10")
        .join("NFSe 512 - Contábil Amostra S-S.pdf");
    assert_eq!(fs::read(&pdf).unwrap(), b"Normal");

    c.portal.documentos.borrow_mut().push(cancelamento(2, 1));
    c.passar_uma_hora();
    let (_, _, outros, _) = concluido(c.baixar());
    assert_eq!(fs::read(&pdf).unwrap(), b"Cancelada");
    assert!(outros.is_empty(), "a nota não é nova");
}

#[test]
fn cancelamento_que_chega_antes_da_nota_vale() {
    let c = Cenario::novo(vec![cancelamento(1, 1), nota(2, 1, "2026-11-30")]);
    assert_eq!(concluido(c.baixar()).0[0].situacao, Situacao::Cancelada);
}

#[test]
fn queda_no_meio_nao_perde_nem_duplica() {
    let c = Cenario::novo((1..=5).map(|n| nota(n, n as u32, "2026-10-31")).collect());
    // O primeiro lote passa; depois o Portal cai até esgotar as tentativas.
    struct Cai<'a>(&'a PortalFalso);
    impl Portal for Cai<'_> {
        fn intervalo(&self) -> Duration {
            Duration::ZERO
        }

        fn consultar(&self, cnpj: &Documento, nsu: u64) -> Resultado<Vec<DocumentoBaixado>> {
            if nsu > 2 {
                return Err(Erro::PortalForaDoAr);
            }
            self.0.consultar(cnpj, nsu)
        }
    }
    let meios = Meios {
        gerar_pdf: &|_, _| Ok(vec![]),
        espera: Duration::ZERO,
    };
    let (envia, _recebe) = mpsc::channel();
    let fim = baixar_com(&meios, &Cai(&c.portal), &c.pedido, &[], &envia, &c.parar);
    assert!(matches!(fim, Err(Erro::PortalForaDoAr)));
    assert_eq!(c.controle().ultimo_nsu, 2);
    assert_eq!(c.controle().pendentes.len(), 2);

    let (_, _, outros, _) = concluido(c.baixar());
    assert_eq!(outros, [(Competencia { ano: 2026, mes: 10 }, 5)]);
    assert_eq!(c.arquivos("2026-10").len(), 10);
}

#[test]
fn portal_que_volta_nao_interrompe() {
    let c = Cenario::novo(vec![nota(1, 1, "2026-11-30")]);
    c.portal.falhas.set(TENTATIVAS - 1);
    assert_eq!(concluido(c.baixar()).0.len(), 1);
}

#[test]
fn pdf_que_falha_mantem_o_xml_e_e_refeito() {
    let c = Cenario::novo(vec![nota(1, 1, "2026-11-30")]);
    c.pdf_falha.set(true);
    assert_eq!(concluido(c.baixar()).1, [chave(1)]);
    assert_eq!(c.arquivos("2026-11").len(), 1);
    c.pdf_falha.set(false);
    assert!(concluido(c.baixar()).1.is_empty());
    assert_eq!(c.arquivos("2026-11").len(), 2);
}

#[test]
fn documento_ilegivel_fica_guardado_e_nao_trava_a_empresa() {
    let mut ruim = nota(1, 1, "2026-11-30");
    ruim.xml = b"<nada/>".to_vec();
    let c = Cenario::novo(vec![ruim, nota(2, 2, "2026-11-30")]);
    let (notas, _, _, nao_organizados) = concluido(c.baixar());
    assert_eq!((notas.len(), nao_organizados), (1, 1));
    let pasta = controle::pasta(c.principal.path(), &c.pedido.empresa.documento);
    assert!(pasta.join("nao-lidos").join("1.xml").exists());
}

#[test]
fn parar_e_continuar_depois() {
    let c = Cenario::novo(vec![nota(1, 1, "2026-11-30")]);
    c.parar.store(true, Ordering::Relaxed);
    assert!(matches!(c.baixar(), Ok(Fim::Parado)));
    c.parar.store(false, Ordering::Relaxed);
    assert_eq!(concluido(c.baixar()).0.len(), 1);
}

#[test]
fn nao_consulta_sem_pasta_nem_com_empresa_em_uso() {
    let mut c = Cenario::novo(vec![nota(1, 1, "2026-11-30")]);
    let trava = controle::travar(c.principal.path(), &c.pedido.empresa.documento).unwrap();
    assert!(matches!(c.baixar(), Err(Erro::EmpresaEmUso)));
    drop(trava);
    c.pedido.pasta_principal = c.principal.path().join("nao existe");
    assert!(matches!(c.baixar(), Err(Erro::PastaInacessivel)));
    assert_eq!(c.portal.consultas.get(), 0);
}

const FILIAL: &str = "99999001000281";

/// A mesma nota, tomada pela filial.
fn nota_da_filial(nsu: u64, fim: u32, competencia: &str) -> DocumentoBaixado {
    let mut documento = nota(nsu, fim, competencia);
    let xml = String::from_utf8(documento.xml).unwrap();
    documento.xml = xml.replace("99999001000100", FILIAL).into_bytes();
    documento
}

fn da_filial(c: &Cenario, mes: &str) -> Vec<String> {
    let pasta = c
        .principal
        .path()
        .join(format!("Padaria Modelo Ltda - {FILIAL}"))
        .join(mes)
        .join("Tomadas");
    let Ok(itens) = fs::read_dir(pasta) else {
        return vec![];
    };
    let mut nomes: Vec<_> = itens
        .map(|i| i.unwrap().file_name().into_string().unwrap())
        .collect();
    nomes.sort();
    nomes
}

fn filiais(fim: Resultado<Fim>) -> Vec<DaFilial> {
    match fim.unwrap() {
        Fim::Concluido { filiais, .. } => filiais,
        outro => panic!("esperava Concluido, veio {outro:?}"),
    }
}

fn controle_da_filial(c: &Cenario) -> Controle {
    controle::carregar(c.principal.path(), &Documento(FILIAL.into())).unwrap()
}

#[test]
fn nota_da_filial_vai_para_a_pasta_da_filial() {
    let c = Cenario::novo(vec![
        nota(1, 1, "2026-11-30"),
        nota_da_filial(2, 2, "2026-11-30"),
        nota_da_filial(3, 3, "2026-10-31"),
    ]);
    let Fim::Concluido {
        notas,
        outros_meses,
        filiais,
        nao_organizados,
        ..
    } = c.baixar().unwrap()
    else {
        panic!("não concluiu");
    };
    assert_eq!((notas.len(), nao_organizados), (1, 0));
    assert_eq!(outros_meses, [(Competencia { ano: 2026, mes: 10 }, 1)]);
    assert_eq!(filiais.len(), 1);
    assert_eq!(filiais[0].empresa.documento.0, FILIAL);
    assert_eq!(filiais[0].notas.len(), 1);

    assert_eq!(c.arquivos("2026-11").len(), 2);
    assert!(c.arquivos("2026-10").is_empty());
    assert_eq!(da_filial(&c, "2026-11").len(), 2);
    assert_eq!(da_filial(&c, "2026-10").len(), 2);
    assert!(c.controle().pendentes.is_empty());
    // A tela Notas baixadas lê cada uma como se fosse uma empresa.
    let lista = |empresa: &Pessoa| {
        crate::acervo::listar(c.principal.path(), empresa, NOVEMBRO)
            .unwrap()
            .len()
    };
    assert_eq!(lista(&c.pedido.empresa), 1);
    assert_eq!(lista(&filiais[0].empresa), 1);
    // Quem baixar a filial pelo certificado dela começa do primeiro NSU.
    assert_eq!(controle_da_filial(&c).ultimo_nsu, 0);
}

/// Antes de separar por filial, estas notas ficavam só na pasta de controle da matriz.
#[test]
fn nota_da_filial_ja_guardada_e_separada_sem_consultar() {
    let c = Cenario::novo(vec![nota(1, 1, "2026-11-30")]);
    concluido(c.baixar());
    let antiga = nota_da_filial(2, 2, "2026-11-30");
    let guardada = controle::xml_guardado(
        c.principal.path(),
        &c.pedido.empresa.documento,
        NOVEMBRO,
        &antiga.chave,
    );
    gravar(&guardada, &antiga.xml).unwrap();
    let consultas = c.portal.consultas.get();

    assert_eq!(filiais(c.baixar())[0].notas.len(), 1);
    assert_eq!(c.portal.consultas.get(), consultas);
    assert_eq!(da_filial(&c, "2026-11").len(), 2);
    assert!(!guardada.exists());
    assert!(matches!(c.baixar(), Ok(Fim::NenhumaNotaNova { .. })));
}

#[test]
fn cancelamento_posterior_chega_a_filial() {
    let c = Cenario::novo(vec![nota_da_filial(1, 1, "2026-11-30")]);
    concluido(c.baixar());
    c.portal.documentos.borrow_mut().push(cancelamento(2, 1));
    c.passar_uma_hora();
    assert_eq!(
        filiais(c.baixar())[0].notas[0].situacao,
        Situacao::Cancelada
    );
    let gravadas = controle_da_filial(&c).gravadas;
    assert_eq!(gravadas[&chave(1)].pdf, Some(Situacao::Cancelada));
}

/// Filial com a consulta dela, como na opção de baixar todos juntos.
fn a_filial(portal: impl Portal + 'static) -> Outro {
    Outro {
        empresa: Pessoa {
            documento: Documento(FILIAL.into()),
            nome: "Padaria Modelo Ltda".into(),
        },
        portal: Box::new(portal),
    }
}

struct Recusa;

impl Portal for Recusa {
    fn intervalo(&self) -> Duration {
        Duration::ZERO
    }

    fn consultar(&self, _: &Documento, _: u64) -> Resultado<Vec<DocumentoBaixado>> {
        Err(Erro::SemProcuracao)
    }
}

#[test]
fn matriz_e_filial_no_mesmo_download() {
    let c = Cenario::novo(vec![nota(1, 1, "2026-11-30")]);
    let da_consulta = || {
        a_filial(PortalFalso {
            documentos: RefCell::new(vec![
                nota_da_filial(1, 2, "2026-11-30"),
                nota_da_filial(2, 3, "2026-11-30"),
            ]),
            falhas: Cell::new(0),
            consultas: Cell::new(0),
        })
    };
    // A matriz já foi baixada há pouco e está no intervalo de 1 hora. A filial, não.
    concluido(c.baixar());
    let juntas = filiais(c.baixar_com_outros(&[da_consulta()]));
    assert_eq!(juntas[0].notas.len(), 2);
    assert_eq!(c.arquivos("2026-11").len(), 2);
    assert_eq!(da_filial(&c, "2026-11").len(), 4);
    assert_eq!(controle_da_filial(&c).ultimo_nsu, 2);
    assert_eq!(c.controle().ultimo_nsu, 1);
    let de_novo = c.baixar_com_outros(&[da_consulta()]);
    assert!(matches!(de_novo, Ok(Fim::NenhumaNotaNova { .. })));
}

#[test]
fn filial_recusada_nao_impede_a_matriz() {
    let c = Cenario::novo(vec![nota(1, 1, "2026-11-30")]);
    let Fim::Concluido {
        notas,
        filiais,
        falhas,
        ..
    } = c.baixar_com_outros(&[a_filial(Recusa)]).unwrap()
    else {
        panic!("não concluiu");
    };
    assert_eq!((notas.len(), filiais.len()), (1, 0));
    assert_eq!(falhas[0].0.documento.0, FILIAL);
    assert_eq!(falhas[0].1, Erro::SemProcuracao.to_string());
    assert_eq!(c.arquivos("2026-11").len(), 2);
}

/// Só tem notas da matriz e das filiais 0003 e 0017. Recusa os números de `recusadas`.
struct ComFiliais {
    recusadas: std::ops::Range<u32>,
}

impl Portal for ComFiliais {
    fn intervalo(&self) -> Duration {
        Duration::ZERO
    }

    fn consultar(&self, cnpj: &Documento, nsu: u64) -> Resultado<Vec<DocumentoBaixado>> {
        let ordem: u32 = cnpj.0[8..12].parse().unwrap();
        if self.recusadas.contains(&ordem) && cnpj.0 != "99999001000100" {
            return Err(Erro::Portal {
                codigo: "E9999".into(),
                mensagem: "não existe".into(),
            });
        }
        if nsu > 1 || !matches!(ordem, 1 | 3 | 17) || cnpj.0 == "99999001000159" {
            return Ok(vec![]);
        }
        let mut documento = nota(1, ordem, "2026-11-30");
        let xml = String::from_utf8(documento.xml).unwrap();
        documento.xml = xml.replace("99999001000100", &cnpj.0).into_bytes();
        Ok(vec![documento])
    }
}

fn procurar(
    quais: Procurar,
    recusadas: std::ops::Range<u32>,
) -> (Vec<String>, Option<String>, bool) {
    let mut c = Cenario::novo(vec![]);
    c.pedido.procurar_filiais = quais;
    let meios = Meios {
        gerar_pdf: &|_, _| Ok(vec![]),
        espera: Duration::ZERO,
    };
    let portal = ComFiliais { recusadas };
    let (envia, recebe) = mpsc::channel();
    let fim = baixar_com(&meios, &portal, &c.pedido, &[], &envia, &c.parar).unwrap();
    let Fim::Concluido {
        notas,
        filiais,
        falha_da_procura,
        ..
    } = fim
    else {
        panic!("não concluiu");
    };
    assert_eq!(notas.len(), 1);
    let achadas = filiais
        .iter()
        .inspect(|f| assert_eq!(f.notas.len(), 1))
        .filter_map(|f| f.empresa.documento.estabelecimento())
        .collect();
    let terminou = recebe.try_iter().any(|a| a == Andamento::ProcuraConcluida);
    (achadas, falha_da_procura, terminou)
}

#[test]
fn acha_as_filiais_sem_ninguem_informar() {
    let esperadas = vec!["Filial 0003".to_string(), "Filial 0017".into()];
    assert_eq!(
        procurar(Procurar::Todas, 0..0),
        (esperadas.clone(), None, true)
    );
    // Número que o Portal recusa não encerra a procura.
    assert_eq!(procurar(Procurar::Todas, 4..9), (esperadas, None, true));
}

#[test]
fn procura_para_quando_acha_as_que_a_pessoa_disse() {
    let com = |quantas| procurar(Procurar::Quantas(quantas), 0..0).0;
    assert!(com(0).is_empty());
    // A 0017 fica de fora: depois da 0003 não pergunta mais nada.
    assert_eq!(com(1), ["Filial 0003"]);
    assert_eq!(com(2), ["Filial 0003", "Filial 0017"]);
    // Disse mais do que o Portal tem: desiste como quem não sabe.
    assert_eq!(com(5), ["Filial 0003", "Filial 0017"]);
}

#[test]
fn procura_toda_recusada_avisa_e_fica_para_depois() {
    let (achadas, falha, terminou) = procurar(Procurar::Todas, 1..9999);
    assert!(achadas.is_empty() && !terminou);
    assert!(falha.is_some_and(|motivo| motivo.contains("E9999")));
}

#[test]
fn nota_entre_matriz_e_filial_fica_nas_duas() {
    let mut entre = nota(1, 1, "2026-11-30");
    entre.xml = String::from_utf8(entre.xml)
        .unwrap()
        .replace("99999006000100</CNPJ>", &format!("{FILIAL}</CNPJ>"))
        .into_bytes();
    let c = Cenario::novo(vec![entre]);
    let Fim::Concluido { notas, filiais, .. } = c.baixar().unwrap() else {
        panic!("não concluiu");
    };
    assert_eq!((notas.len(), filiais[0].notas.len()), (1, 1));
    assert_eq!(c.arquivos("2026-11").len(), 2);
    assert_eq!(
        controle_da_filial(&c).gravadas[&chave(1)].tipo,
        Tipo::Prestada
    );
}

#[test]
fn filial_em_uso_nao_perde_a_nota() {
    let c = Cenario::novo(vec![nota_da_filial(1, 1, "2026-10-31")]);
    let trava = controle::travar(c.principal.path(), &Documento(FILIAL.into())).unwrap();
    assert!(matches!(c.baixar(), Err(Erro::EmpresaEmUso)));
    drop(trava);
    concluido(c.baixar());
    assert_eq!(da_filial(&c, "2026-10").len(), 2);
}
