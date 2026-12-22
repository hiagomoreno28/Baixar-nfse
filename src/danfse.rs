//! PDF da nota no modelo do Anexo I da Nota Técnica 008, versão 1.03.01.
//!
//! As posições seguem o item 2.4.5 da nota. Blocos e linhas que ela deixa suprimir saem da
//! página, e o espaço vai para a descrição do serviço e as informações complementares.

mod pagina;
mod tabelas;

use roxmltree::Node;

use crate::erro::Resultado;
use crate::modelo::{Centavos, Situacao};
use crate::xml::{abrir, decodificar, descendente, emitido_pelo_prestador, falta, filho};
use pagina::{ALTURA, Fontes, LARGURA, Letra, Pagina};
use tabelas::{descricao, municipio, uf};

/// Início de cada uma das quatro colunas e largura de uma, em centímetros.
const COLUNAS: [f32; 4] = [0.30, 5.41, 10.51, 15.62];
const LARGURA_DA_COLUNA: f32 = 5.09;
const LARGURA_TODA: f32 = 20.40;
const ALTURA_DA_LINHA: f32 = 0.645;
/// Bloco que só diz "não identificado".
const ALTURA_DO_AVISO: f32 = 0.36;
const ALTURA_DO_TEXTO: f32 = 0.29;
const FIM_DA_PAGINA: f32 = ALTURA - 0.30;
const RECUO: f32 = 0.10;

const CONSULTA_PUBLICA: &str = "https://www.nfse.gov.br/ConsultaPublica/?tpc=1&chave=";

/// Recebe o XML inteiro porque o modelo usa mais campos do que `Nota` guarda.
/// Cancelada ou substituída sai com marca d'água.
pub fn gerar(xml: &[u8], situacao: Situacao) -> Resultado<Vec<u8>> {
    montar(xml, situacao, |danfse| {
        let numero = texto_em(danfse.nfse, "nNFSe").unwrap_or_default();
        danfse.pagina.finalizar(&format!("NFS-e {numero}"))
    })
}

fn montar<T>(
    xml: &[u8],
    situacao: Situacao,
    usar: impl FnOnce(Danfse<'_, '_>) -> Resultado<T>,
) -> Resultado<T> {
    let texto = decodificar(xml);
    let documento = abrir(&texto)?;
    let nfse = descendente(documento.root(), "infNFSe").ok_or_else(|| falta("infNFSe"))?;
    let dps = em(nfse, "DPS/infDPS").ok_or_else(|| falta("infDPS"))?;
    let mut danfse = Danfse {
        pagina: Pagina::nova(Fontes::do_sistema()?)?,
        nfse,
        dps,
        y: 0.0,
    };
    danfse.pagina.marca = match situacao {
        Situacao::Normal => None,
        Situacao::Cancelada => Some("CANCELADA"),
        Situacao::Substituida => Some("SUBSTITUÍDA"),
    };
    danfse.montar()?;
    usar(danfse)
}

struct Danfse<'a, 'i> {
    pagina: Pagina<'static>,
    nfse: Node<'a, 'i>,
    dps: Node<'a, 'i>,
    /// Topo da próxima linha.
    y: f32,
}

/// Coluna inicial, quantas colunas ocupa, título e conteúdo.
type Campo<'t> = (usize, usize, &'t str, Option<String>);

impl Danfse<'_, '_> {
    fn montar(&mut self) -> Resultado<()> {
        self.cabecalho();
        self.identificacao()?;
        self.prestador();
        self.tomador();
        self.destinatario();
        self.intermediario();

        // O que vem depois da descrição tem altura conhecida, então dá para saber quanto sobra.
        let inicio_do_servico = self.y;
        let descricao = texto_em(self.dps, "serv/cServ/xDescServ").unwrap_or_else(traco);
        let complementares = self.complementares();
        let (linhas_do_servico, linhas_do_fim) = {
            self.servico(&[]);
            self.tributos_e_totais();
            let sobra = FIM_DA_PAGINA - self.y - ALTURA_DO_AVISO;
            self.repartir(sobra, &descricao, &complementares)
        };
        self.pagina.desfazer_abaixo_de(inicio_do_servico);
        self.y = inicio_do_servico;

        self.servico(&linhas_do_servico);
        self.tributos_e_totais();
        self.bloco();
        self.titulo_do_bloco("INFORMAÇÕES COMPLEMENTARES", LARGURA_TODA, ALTURA_DO_AVISO);
        self.y += ALTURA_DO_AVISO;
        self.paragrafo(&linhas_do_fim);
        Ok(())
    }

    fn cabecalho(&mut self) {
        let mostrar_municipio = !self.fora_do_issqn();
        let p = &mut self.pagina;
        p.sombra(0.30, 0.30, LARGURA_TODA, 1.16);
        p.logo(0.49, 0.44, 4.0);
        let meio = LARGURA / 2.0;
        p.escrever_no_meio(meio, 0.66, 9.0, false, "DANFSe v2.1");
        p.escrever_no_meio(meio, 1.02, 9.0, false, "Documento Auxiliar da NFS-e");
        let ambiente = texto_em(self.dps, "tpAmb");
        if ambiente.as_deref() == Some("2") {
            p.escrever_no_meio(meio, 1.38, 9.0, true, "NFS-e SEM VALIDADE JURÍDICA");
        }

        let x = COLUNAS[3] + RECUO;
        let largura = LARGURA_DA_COLUNA - 2.0 * RECUO;
        if mostrar_municipio {
            let nome = texto_em(self.nfse, "xLocEmi").unwrap_or_else(traco);
            let texto = match texto_em(self.nfse, "emit/enderNac/UF") {
                Some(uf) => format!("Município: {nome} / {uf}"),
                None => format!("Município: {nome}"),
            };
            let linhas = p.quebrar(Letra::Conteudo, 8.0, largura, &texto);
            for (i, linha) in linhas.iter().take(2).enumerate() {
                p.escrever(x, 0.58 + i as f32 * 0.31, Letra::Conteudo, 8.0, linha);
            }
        }
        let gerador = codigo(self.nfse, "ambGer").unwrap_or_else(traco);
        let ambiente = codigo(self.dps, "tpAmb").unwrap_or_else(traco);
        let gerador = format!("Ambiente Gerador: {gerador}");
        let ambiente = format!("Tipo de Ambiente: {ambiente}");
        p.escrever(x, 1.15, Letra::Conteudo, 6.0, &gerador);
        p.escrever(x, 1.40, Letra::Conteudo, 6.0, &ambiente);
        p.linha(1.47);
    }

    fn identificacao(&mut self) -> Resultado<()> {
        let id = self.nfse.attribute("Id").unwrap_or_default();
        let chave = id.strip_prefix("NFS").unwrap_or(id).to_string();
        let endereco = format!("{CONSULTA_PUBLICA}{chave}");
        let (nfse, dps) = (self.nfse, self.dps);
        self.y = 1.55;
        self.identificar(&[(0, 3, "CHAVE DE ACESSO DA NFS-e", Some(chave))]);
        self.identificar(&[
            (0, 1, "NÚMERO DA NFS-e", texto_em(nfse, "nNFSe")),
            (1, 1, "COMPETÊNCIA DA NFS-e", data(dps, "dCompet")),
            (
                2,
                1,
                "DATA E HORA DA EMISSÃO DA NFS-e",
                data_e_hora(nfse, "dhProc"),
            ),
        ]);
        self.identificar(&[
            (0, 1, "NÚMERO DA DPS", texto_em(dps, "nDPS")),
            (1, 1, "SÉRIE DA DPS", texto_em(dps, "serie")),
            (
                2,
                1,
                "DATA E HORA DA EMISSÃO DA DPS",
                data_e_hora(dps, "dhEmi"),
            ),
        ]);
        self.pagina
            .sombra(COLUNAS[0], self.y - 0.05, LARGURA_DA_COLUNA, 0.68);
        // Nos leiautes até a versão 1.01, a finalidade fica no grupo IBSCBS.
        let finalidade = codigo(dps, "finNFSe").or_else(|| codigo(dps, "IBSCBS/finNFSe"));
        self.identificar(&[
            (0, 1, "EMITENTE DA NFS-e", codigo(dps, "tpEmit")),
            (1, 1, "SITUAÇÃO DA NFS-e", codigo(nfse, "cStat")),
            (2, 1, "FINALIDADE", finalidade),
        ]);

        self.pagina.qr(17.48, 1.67, 1.52, &endereco)?;
        let aviso = "A autenticidade desta NFS-e pode ser verificada pela leitura deste código QR \
                     ou pela consulta da chave de acesso no portal nacional da NFS-e";
        let linhas = self.pagina.quebrar(Letra::Conteudo, 6.0, 4.80, aviso);
        for (i, linha) in linhas.iter().enumerate() {
            let y = 3.50 + i as f32 * 0.24;
            self.pagina.escrever(15.75, y, Letra::Conteudo, 6.0, linha);
        }
        self.y = 4.34;
        Ok(())
    }

    fn prestador(&mut self) {
        let (nfse, dps) = (self.nfse, self.dps);
        let prest = em(dps, "prest");
        // O emitente repete o prestador com os dados do cadastro, que a DPS pode não trazer.
        let emit = em(nfse, "emit").filter(|_| emitido_pelo_prestador(dps));
        self.bloco();
        self.participante("PRESTADOR / FORNECEDOR", [prest, emit], true);
        self.linha(&[
            (
                0,
                1,
                "Simples Nacional na Data de Competência",
                codigo(dps, "prest/regTrib/opSimpNac"),
            ),
            (
                1,
                2,
                "Regime de Apuração Tributária pelo SN",
                codigo(dps, "prest/regTrib/regApTribSN"),
            ),
            (
                3,
                1,
                "Reg. Apur. Tributária pelo SN para IBS/CBS",
                codigo(dps, "prest/regTrib/regApIBSCBSSN"),
            ),
        ]);
    }

    fn tomador(&mut self) {
        self.bloco();
        match em(self.dps, "toma") {
            Some(toma) => self.participante("TOMADOR / ADQUIRENTE", [Some(toma), None], true),
            None => self.aviso("TOMADOR/ADQUIRENTE DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e"),
        }
    }

    fn destinatario(&mut self) {
        self.bloco();
        let no_campo = |nome: &str| {
            texto_em(self.dps, nome).or_else(|| texto_em(self.dps, &format!("IBSCBS/{nome}")))
        };
        if no_campo("indDest").as_deref() == Some("0") && em(self.dps, "toma").is_some() {
            self.aviso("O DESTINATÁRIO É O PRÓPRIO TOMADOR/ADQUIRENTE DA OPERAÇÃO");
            return;
        }
        match em(self.dps, "dest").or_else(|| em(self.dps, "IBSCBS/dest")) {
            Some(dest) => self.participante("DESTINATÁRIO DA OPERAÇÃO", [Some(dest), None], false),
            None => self.aviso("DESTINATÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e"),
        }
    }

    fn intermediario(&mut self) {
        self.bloco();
        match em(self.dps, "interm") {
            Some(i) => self.participante("INTERMEDIÁRIO DA OPERAÇÃO", [Some(i), None], true),
            None => self.aviso("INTERMEDIÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e"),
        }
    }

    /// Três linhas de dados de uma pessoa. O segundo grupo completa o que falta no primeiro.
    fn participante(
        &mut self,
        titulo: &str,
        grupos: [Option<Node<'_, '_>>; 2],
        com_inscricao: bool,
    ) {
        let grupos: Vec<_> = grupos.into_iter().flatten().collect();
        let campo = |nome: &str| grupos.iter().find_map(|g| texto_em(*g, nome));
        let documento = campo("CNPJ")
            .map(|t| mascara(&t, "##.###.###/####-##"))
            .or_else(|| campo("CPF").map(|t| mascara(&t, "###.###.###-##")))
            .or_else(|| campo("NIF"));
        let endereco = grupos.iter().find_map(|g| Endereco::ler(*g));

        self.titulo_do_bloco(titulo, LARGURA_DA_COLUNA, ALTURA_DA_LINHA - 0.02);
        let mut primeira = vec![(1, 1, "CNPJ / CPF / NIF", documento)];
        if com_inscricao {
            primeira.push((2, 1, "Indicador Municipal (Inscrição)", campo("IM")));
        }
        primeira.push((3, 1, "Telefone", campo("fone").map(|t| telefone(&t))));
        self.linha(&primeira);
        let (cidade, codigos, rua) = match endereco {
            Some(e) => (e.cidade, e.codigos, e.rua),
            None => (None, None, None),
        };
        self.linha(&[
            (0, 2, "Nome / Nome Empresarial", campo("xNome")),
            (2, 1, "Município / Sigla UF", cidade),
            (3, 1, "Código IBGE / CEP", codigos),
        ]);
        self.linha(&[(0, 2, "Endereço", rua), (2, 2, "E-mail", campo("email"))]);
    }

    fn servico(&mut self, linhas_da_descricao: &[String]) {
        let (nfse, dps) = (self.nfse, self.dps);
        self.bloco();
        self.titulo_do_bloco(
            "SERVIÇO PRESTADO",
            LARGURA_DA_COLUNA,
            ALTURA_DA_LINHA - 0.02,
        );
        let nacional = texto_em(dps, "serv/cServ/cTribNac").map(|t| mascara(&t, "##.##.##"));
        let municipal = texto_em(dps, "serv/cServ/cTribMun");
        let estado = texto_em(dps, "serv/locPrest/cLocPrestacao").and_then(|c| uf(&c));
        let pais = texto_em(dps, "serv/locPrest/cPaisPrestacao")
            .or_else(|| estado.is_some().then(|| "BR".into()));
        self.linha(&[
            (
                1,
                1,
                "Código de Tributação Nacional / Municipal",
                juntar([nacional, municipal], " / "),
            ),
            (
                2,
                1,
                "Código da NBS",
                texto_em(dps, "serv/cServ/cNBS").map(|t| mascara(&t, "#.####.##.##")),
            ),
            (
                3,
                1,
                "Local da Prestação / Sigla UF / País",
                juntar(
                    [
                        texto_em(nfse, "xLocPrestacao"),
                        estado.map(String::from),
                        pais,
                    ],
                    " / ",
                ),
            ),
        ]);
        let tributacao = texto_em(nfse, "xTribMun")
            .or_else(|| texto_em(nfse, "xTribNac"))
            .unwrap_or_else(traco);
        self.conteudo(0, LARGURA_TODA, self.y + 0.22, &tributacao);
        self.y += 0.38;
        if let Some(atividade) = codigo(dps, "serv/cServ/cAtvSN") {
            self.linha(&[(
                0,
                4,
                "Código da Atividade do Simples Nacional",
                Some(atividade),
            )]);
        }
        self.titulo(0, "Descrição do Serviço");
        self.y += 0.27;
        self.paragrafo(linhas_da_descricao);
    }

    fn tributos_e_totais(&mut self) {
        self.issqn();
        self.federais();
        self.ibs_cbs();
        self.simples_nacional();
        self.totais();
    }

    fn issqn(&mut self) {
        let (nfse, dps) = (self.nfse, self.dps);
        self.bloco();
        if self.fora_do_issqn() {
            self.aviso("TRIBUTAÇÃO MUNICIPAL (ISSQN) - OPERAÇÃO NÃO SUJEITA AO ISSQN");
            return;
        }
        const MUN: &str = "valores/trib/tribMun";
        let mun = em(dps, MUN);
        let do_mun = |nome: &str| mun.and_then(|m| codigo(m, nome));
        self.titulo_do_bloco(
            "TRIBUTAÇÃO MUNICIPAL (ISSQN)",
            LARGURA_DA_COLUNA,
            ALTURA_DA_LINHA - 0.02,
        );
        let estado = texto_em(nfse, "cLocIncid").and_then(|c| uf(&c));
        let pais = mun
            .and_then(|m| texto_em(m, "cPaisResult"))
            .or_else(|| estado.is_some().then(|| "BR".into()));
        self.linha(&[
            (1, 1, "Tipo de Tributação do ISSQN", do_mun("tribISSQN")),
            (
                2,
                2,
                "Município / Sigla UF / País de Incidência do ISSQN",
                juntar(
                    [texto_em(nfse, "xLocIncid"), estado.map(String::from), pais],
                    " / ",
                ),
            ),
        ]);
        self.linha_se_houver(&[
            (
                0,
                1,
                "Regime Especial de Tributação do ISSQN",
                codigo(dps, "prest/regTrib/regEspTrib"),
            ),
            (1, 1, "Tipo de Imunidade do ISSQN", do_mun("tpImunidade")),
            (
                2,
                1,
                "Suspensão da Exigibilidade do ISSQN",
                do_mun("exigSusp/tpSusp"),
            ),
            (
                3,
                1,
                "Número Processo Suspensão",
                do_mun("exigSusp/nProcesso"),
            ),
        ]);
        let calculo_do_bm =
            reais(nfse, "valores/vCalcBM").or_else(|| mun.and_then(|m| reais(m, "BM/vRedBCBM")));
        // Até a versão 1.01 do leiaute, os ajustes se chamavam dedução/redução.
        let ajustes = somar(&[
            valor(dps, "valores/vAjusteBC/vAjusteBCISSQN"),
            valor(dps, "valores/vDedRed/vDR"),
            valor(nfse, "valores/vCalcAjusteBCISSQN"),
            valor(nfse, "valores/vCalcDR"),
        ]);
        self.linha_se_houver(&[
            (0, 1, "Benefício Municipal", codigo(nfse, "valores/tpBM")),
            (1, 1, "Cálculo do BM", calculo_do_bm),
            (
                2,
                1,
                "Total de Ajustes (Deduções/Reduções)",
                ajustes.map(em_reais),
            ),
            (
                3,
                1,
                "Desconto Incondicionado",
                reais(dps, "valores/vDescCondIncond/vDescIncond"),
            ),
        ]);
        self.linha(&[
            (0, 1, "BC ISSQN", reais(nfse, "valores/vBC")),
            (
                1,
                1,
                "Alíquota Aplicada",
                percentual(nfse, "valores/pAliqAplic"),
            ),
            (2, 1, "Retenção do ISSQN", do_mun("tpRetISSQN")),
            (3, 1, "ISSQN Apurado", reais(nfse, "valores/vISSQN")),
        ]);
    }

    fn federais(&mut self) {
        let fed = em(self.dps, "valores/trib/tribFed");
        let valor = |nome: &str| fed.and_then(|f| valor(f, nome));
        let (csll, pis, cofins) = (
            valor("vRetCSLL"),
            valor("piscofins/vPis"),
            valor("piscofins/vCofins"),
        );
        let retencao = fed.and_then(|f| texto_em(f, "piscofins/tpRetPisCofins"));
        // Só no código 1 os valores de PIS e Cofins são os retidos.
        let pis_cofins_retidos = retencao.as_deref() == Some("1");
        let contribuicoes = if pis_cofins_retidos {
            somar(&[csll, pis, cofins])
        } else {
            csll
        };
        let proprio = |v| {
            if pis_cofins_retidos {
                Some(Centavos(0))
            } else {
                v
            }
        };

        self.bloco();
        self.titulo_do_bloco(
            "TRIBUTAÇÃO FEDERAL (EXCETO CBS)",
            LARGURA_DA_COLUNA,
            ALTURA_DA_LINHA - 0.02,
        );
        self.linha(&[
            (1, 1, "IRRF", valor("vRetIRRF").map(em_reais)),
            (
                2,
                1,
                "Contribuição Previdenciária - Retida",
                valor("vRetCP").map(em_reais),
            ),
            (
                3,
                1,
                "Contribuições Sociais - Retidas",
                contribuicoes.map(em_reais),
            ),
        ]);
        let ano = texto_em(self.dps, "dCompet").and_then(|d| d.get(..4)?.parse::<i32>().ok());
        if ano.is_none_or(|ano| ano <= 2026) {
            self.linha(&[
                (
                    0,
                    1,
                    "PIS - Débito Apuração Própria",
                    proprio(pis).map(em_reais),
                ),
                (
                    1,
                    1,
                    "COFINS - Débito Apuração Própria",
                    proprio(cofins).map(em_reais),
                ),
                (
                    2,
                    2,
                    "Descrição Contrib. Sociais - Retidas",
                    fed.and_then(|f| codigo(f, "piscofins/tpRetPisCofins")),
                ),
            ]);
        }
    }

    fn ibs_cbs(&mut self) {
        let dps = self.dps;
        let ibs = em(self.nfse, "IBSCBS");
        let real = |nome: &str| ibs.and_then(|i| reais(i, nome));
        let taxa = |nome: &str| ibs.and_then(|i| percentual(i, nome));

        self.bloco();
        self.titulo_do_bloco(
            "TRIBUTAÇÃO IBS / CBS",
            LARGURA_DA_COLUNA,
            ALTURA_DA_LINHA - 0.02,
        );
        // Até a versão 1.01, CST e classificação ficam um nível abaixo, em gIBSCBS.
        let classe = |nome: &str| {
            ["trib", "trib/gIBSCBS"]
                .iter()
                .find_map(|g| texto_em(dps, &format!("IBSCBS/valores/{g}/{nome}")))
        };
        let local = ibs.and_then(|i| texto_em(i, "cLocalidadeIncid"));
        self.linha(&[
            (
                1,
                1,
                "CST / cClassTrib",
                juntar([classe("CST"), classe("cClassTrib")], " / "),
            ),
            (
                2,
                2,
                "Indicador de Operação / Código IBGE Incidência / Município Incidência / Sigla UF",
                juntar(
                    [
                        texto_em(dps, "IBSCBS/cIndOp"),
                        local.clone(),
                        ibs.and_then(|i| texto_em(i, "xLocalidadeIncid")),
                        local.and_then(|c| uf(&c)).map(String::from),
                    ],
                    " / ",
                ),
            ),
        ]);
        // Sem o grupo IBSCBS não há base de cálculo para ajustar.
        let ajustes = ibs.and_then(|i| {
            somar(&[
                valor(dps, "valores/vDescCondIncond/vDescIncond"),
                valor(i, "valores/vCalcAjusteBCIBSCBS"),
                valor(i, "valores/vCalcReeRepRes"),
                valor(self.nfse, "valores/vISSQN"),
                valor(dps, "valores/trib/tribFed/piscofins/vPis"),
                valor(dps, "valores/trib/tribFed/piscofins/vCofins"),
                valor(dps, "valores/vAjusteBC/vAjusteBCIBSCBSComExt"),
            ])
        });
        self.linha(&[
            (
                0,
                1,
                "Ajustes da Base de Cálculo",
                // A nota técnica manda mostrar sem o sinal.
                ajustes.map(|v| em_reais(Centavos(v.0.abs()))),
            ),
            (1, 1, "Base de Cálculo Após Ajustes", real("valores/vBC")),
            (
                2,
                1,
                "Red. Alíquota IBS / Red. Alíquota CBS",
                lado_a_lado([
                    taxa("valores/uf/pRedAliqUF"),
                    taxa("valores/mun/pRedAliqMun"),
                    taxa("valores/fed/pRedAliqCBS"),
                ]),
            ),
            (
                3,
                1,
                "Alíquota - IBS UF / IBS Mun",
                lado_a_lado([taxa("valores/uf/pIBSUF"), taxa("valores/mun/pIBSMun")]),
            ),
        ]);
        self.linha(&[
            (
                0,
                1,
                "Alíq. Efetiva Municipal - IBS",
                taxa("valores/mun/pAliqEfetMun"),
            ),
            (
                1,
                1,
                "Valor Apurado Municipal - IBS",
                real("totCIBS/gIBS/gIBSMunTot/vIBSMun"),
            ),
            (
                2,
                1,
                "Alíq. Efetiva Estadual - IBS",
                taxa("valores/uf/pAliqEfetUF"),
            ),
            (
                3,
                1,
                "Valor Apurado Estadual - IBS",
                real("totCIBS/gIBS/gIBSUFTot/vIBSUF"),
            ),
        ]);
        self.linha(&[
            (
                0,
                1,
                "Valor Total Apurado - IBS",
                real("totCIBS/gIBS/vIBSTot"),
            ),
            (1, 1, "Alíquota - CBS", taxa("valores/fed/pCBS")),
            (
                2,
                1,
                "Alíquota Efetiva - CBS",
                taxa("valores/fed/pAliqEfetCBS"),
            ),
            (3, 1, "Valor Total Apurado - CBS", real("totCIBS/gCBS/vCBS")),
        ]);
    }

    fn simples_nacional(&mut self) {
        let optante = texto_em(self.dps, "prest/regTrib/opSimpNac");
        if optante.is_none_or(|codigo| codigo == "1") {
            return;
        }
        let ibs = em(self.nfse, "IBSCBS");
        let real = |nome: &str| ibs.and_then(|i| reais(i, nome));
        let taxa = |nome: &str| ibs.and_then(|i| percentual(i, nome));
        self.bloco();
        self.titulo_do_bloco(
            "SIMPLES NACIONAL",
            LARGURA_DA_COLUNA,
            ALTURA_DA_LINHA - 0.02,
        );
        self.linha(&[(
            1,
            1,
            "Receita Bruta no Simples Nacional",
            real("valores/vReceitaBrutaSN"),
        )]);
        self.linha_se_houver(&[
            (
                0,
                1,
                "Alíq. Total do IBS no Simples Nacional",
                taxa("totCIBS/gTribSN/pIBSSN"),
            ),
            (
                1,
                1,
                "Valor Apurado do IBS no Simples Nacional",
                real("totCIBS/gTribSN/vIBSSN"),
            ),
            (
                2,
                1,
                "Alíq. da CBS no Simples Nacional",
                taxa("totCIBS/gTribSN/pCBSSN"),
            ),
            (
                3,
                1,
                "Valor Apurado da CBS no Simples Nacional",
                real("totCIBS/gTribSN/vCBSSN"),
            ),
        ]);
    }

    fn totais(&mut self) {
        let (nfse, dps) = (self.nfse, self.dps);
        self.bloco();
        self.titulo_do_bloco(
            "VALOR TOTAL DA NFS-e",
            LARGURA_DA_COLUNA,
            ALTURA_DA_LINHA - 0.02,
        );
        self.linha(&[
            (
                1,
                1,
                "VALOR DA OPERAÇÃO / SERVIÇO",
                reais(dps, "valores/vServPrest/vServ"),
            ),
            (
                2,
                1,
                "Desconto Incondicionado",
                reais(dps, "valores/vDescCondIncond/vDescIncond"),
            ),
            (
                3,
                1,
                "Desconto Condicionado",
                reais(dps, "valores/vDescCondIncond/vDescCond"),
            ),
        ]);
        self.pagina.sombra(
            COLUNAS[3],
            self.y + 0.01,
            LARGURA_DA_COLUNA - 0.01,
            ALTURA_DA_LINHA - 0.02,
        );
        let total_ibs_cbs = somar(&[
            valor(nfse, "IBSCBS/totCIBS/gIBS/vIBSTot"),
            valor(nfse, "IBSCBS/totCIBS/gCBS/vCBS"),
        ]);
        self.linha(&[
            (
                0,
                1,
                "Total das Retenções (ISSQN / Federais)",
                reais(nfse, "valores/vTotalRet"),
            ),
            (1, 1, "VALOR LÍQUIDO DA NFS-e", reais(nfse, "valores/vLiq")),
            (2, 1, "Total do IBS/CBS", total_ibs_cbs.map(em_reais)),
            (
                3,
                1,
                "VALOR LÍQUIDO DA NFS-e + IBS/CBS",
                reais(nfse, "IBSCBS/totCIBS/vTotNF").or_else(|| reais(nfse, "valores/vLiq")),
            ),
        ]);
    }

    fn complementares(&self) -> Complementares {
        let (nfse, dps) = (self.nfse, self.dps);
        let mut outras = vec![];
        let mut incluir = |rotulo: &str, texto: Option<String>| {
            if let Some(texto) = texto {
                outras.push(format!("{rotulo}: {texto}"));
            }
        };
        incluir("NFS-e Subst.", texto_em(dps, "subst/chSubstda"));
        incluir("Doc. Ref.", texto_em(dps, "serv/infoCompl/docRef"));
        if let Some(obra) = em(dps, "serv/obra") {
            incluir("Inf. Obra - Cód. Obra", texto_em(obra, "cObra"));
            incluir("Inf. Obra - CIB", texto_em(obra, "cCIB"));
            incluir("Inf. Obra - CEP", texto_em(obra, "end/CEP"));
            incluir(
                "Inf. Obra - CEP Ext.",
                texto_em(obra, "end/endExt/cEndPost"),
            );
            incluir("Insc. Imob.", texto_em(obra, "inscImobFisc"));
        }
        if let Some(imovel) = em(dps, "IBSCBS/imovel") {
            // A partir da versão 1.02, um imóvel pode ter várias unidades.
            let unidades: Vec<_> = imovel
                .children()
                .filter(|n| n.tag_name().name() == "gUnidImob")
                .collect();
            let unidades = if unidades.is_empty() {
                vec![imovel]
            } else {
                unidades
            };
            for unidade in unidades {
                incluir("Inf. Imóvel - CIB", texto_em(unidade, "cCIB"));
                incluir("Inf. Imóvel - CEP", texto_em(unidade, "end/CEP"));
                incluir("Insc. Imob.", texto_em(unidade, "inscImobFisc"));
            }
        }
        incluir("Cod. Evt.", texto_em(dps, "serv/atvEvento/idAtvEvt"));
        incluir("Doc. Tec.", texto_em(dps, "serv/infoCompl/idDocTec"));
        incluir("Núm. Ped.", texto_em(dps, "serv/infoCompl/xPed"));
        let itens = em(dps, "serv/infoCompl/gItemPed").map(|grupo| {
            grupo
                .children()
                .filter(|n| n.tag_name().name() == "xItemPed")
                .filter_map(|n| n.text())
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(", ")
        });
        incluir("Item Ped.", itens.filter(|i| !i.is_empty()));
        incluir("Inf. A. T. Mun.", texto_em(nfse, "xOutInf"));
        Complementares {
            contribuinte: texto_em(dps, "serv/infoCompl/xInfComp"),
            outras: outras.join(" | "),
            tributos: self.tributos_aproximados(),
        }
    }

    fn tributos_aproximados(&self) -> String {
        let total = em(self.dps, "valores/trib/totTrib");
        if let Some(aliquota) = total.and_then(|t| percentual(t, "pTotTribSN")) {
            return format!(
                "Totais Aproximados dos Tributos cfe. Lei nº 12.741/2012: Alíquota no Simples \
                 Nacional: {aliquota}"
            );
        }
        let parte = |sufixo: &str| {
            total
                .and_then(|t| {
                    reais(t, &format!("vTotTrib/vTotTrib{sufixo}"))
                        .or_else(|| percentual(t, &format!("pTotTrib/pTotTrib{sufixo}")))
                })
                .unwrap_or_else(traco)
        };
        format!(
            "Totais Aproximados dos Tributos cfe. Lei nº 12.741/2012: Federais: {}; Estaduais: \
             {}; Municipais: {}",
            parte("Fed"),
            parte("Est"),
            parte("Mun")
        )
    }

    /// Divide o espaço que sobrou entre a descrição e as informações complementares. Se não
    /// couber, corta primeiro o texto livre do contribuinte e depois a descrição, como pede a
    /// nota técnica.
    fn repartir(
        &self,
        sobra: f32,
        descricao: &str,
        complementares: &Complementares,
    ) -> (Vec<String>, Vec<String>) {
        let largura = LARGURA_TODA - 2.0 * RECUO;
        let quebrar = |texto: &str| self.pagina.quebrar(Letra::Conteudo, 7.0, largura, texto);
        let total = (sobra / ALTURA_DO_TEXTO).max(2.0) as usize;

        let tributos = quebrar(&complementares.tributos);
        let sem_o_livre = quebrar(&complementares.outras).len() + tributos.len();
        let mut do_servico = quebrar(descricao);
        self.cortar(&mut do_servico, total.saturating_sub(sem_o_livre).max(1));

        let resta = total
            .saturating_sub(do_servico.len() + tributos.len())
            .max(1);
        let com_o_livre = |livre: &str| {
            let livre = (!livre.is_empty()).then(|| format!("Inf. Cont.: {livre}"));
            let outras = Some(complementares.outras.clone()).filter(|o| !o.is_empty());
            juntar([livre, outras], " | ").unwrap_or_default()
        };
        let livre = complementares.contribuinte.as_deref().unwrap_or_default();
        let mut do_fim = quebrar(&com_o_livre(livre));
        if do_fim.len() > resta {
            // Procura o maior pedaço que cabe.
            let letras: Vec<char> = livre.chars().collect();
            let cortado = |n: usize| {
                let inicio: String = letras[..n].iter().collect();
                quebrar(&com_o_livre(&format!("{}...", inicio.trim_end())))
            };
            let (mut cabe, mut passa) = (0, letras.len());
            while passa - cabe > 1 {
                let meio = usize::midpoint(cabe, passa);
                if cortado(meio).len() <= resta {
                    cabe = meio;
                } else {
                    passa = meio;
                }
            }
            do_fim = cortado(cabe);
            self.cortar(&mut do_fim, resta);
        }
        do_fim.extend(tributos);
        (do_servico, do_fim)
    }

    fn cortar(&self, linhas: &mut Vec<String>, maximo: usize) {
        if linhas.len() > maximo {
            linhas.truncate(maximo);
            if let Some(ultima) = linhas.last_mut() {
                let largura = LARGURA_TODA - 2.0 * RECUO;
                // O espaço a mais obriga a trocar o fim da linha pelas reticências.
                *ultima = self
                    .pagina
                    .caber(Letra::Conteudo, 7.0, largura, &format!("{ultima}..."));
            }
        }
    }

    /// Serviços do item 99 da lista nacional não têm ISSQN.
    fn fora_do_issqn(&self) -> bool {
        texto_em(self.dps, "serv/cServ/cTribNac").is_some_and(|c| c.starts_with("99"))
    }

    fn bloco(&mut self) {
        self.pagina.linha(self.y);
    }

    fn titulo_do_bloco(&mut self, titulo: &str, largura: f32, altura: f32) {
        self.pagina
            .sombra(COLUNAS[0], self.y + 0.01, largura, altura);
        self.pagina.escrever(
            COLUNAS[0] + RECUO,
            self.y + 0.26,
            Letra::Titulo,
            7.0,
            titulo,
        );
    }

    fn aviso(&mut self, texto: &str) {
        self.titulo_do_bloco(texto, LARGURA_TODA, ALTURA_DO_AVISO - 0.02);
        self.y += ALTURA_DO_AVISO;
    }

    fn identificar(&mut self, campos: &[Campo<'_>]) {
        for (coluna, colunas, titulo, texto) in campos {
            let x = COLUNAS[*coluna] + RECUO;
            self.pagina
                .escrever(x, self.y + 0.20, Letra::Titulo, 7.0, titulo);
            let texto = texto.clone().unwrap_or_else(traco);
            self.conteudo(*coluna, largura_de(*colunas), self.y + 0.50, &texto);
        }
        self.y += 0.69;
    }

    fn linha(&mut self, campos: &[Campo<'_>]) {
        for (coluna, colunas, titulo, texto) in campos {
            self.titulo_ate(*coluna, *colunas, titulo);
            let texto = texto.clone().unwrap_or_else(traco);
            self.conteudo(*coluna, largura_de(*colunas), self.y + 0.52, &texto);
        }
        self.y += ALTURA_DA_LINHA;
    }

    /// Linha que a nota técnica deixa suprimir quando nenhum campo tem dado.
    fn linha_se_houver(&mut self, campos: &[Campo<'_>]) {
        if campos.iter().any(|(_, _, _, texto)| texto.is_some()) {
            self.linha(campos);
        }
    }

    fn titulo(&mut self, coluna: usize, titulo: &str) {
        self.titulo_ate(coluna, 1, titulo);
    }

    fn titulo_ate(&mut self, coluna: usize, colunas: usize, titulo: &str) {
        // Os títulos em maiúsculas do bloco de totais usam a letra dos títulos de bloco.
        let grande = titulo.starts_with("VALOR ");
        let tamanho = if grande { 7.0 } else { 6.0 };
        let largura = largura_de(colunas) - RECUO;
        let titulo = self.pagina.caber(Letra::Titulo, tamanho, largura, titulo);
        let x = COLUNAS[coluna] + RECUO;
        self.pagina
            .escrever(x, self.y + 0.23, Letra::Titulo, tamanho, &titulo);
    }

    fn conteudo(&mut self, coluna: usize, largura: f32, y: f32, texto: &str) {
        let junto = texto.split_whitespace().collect::<Vec<_>>().join(" ");
        let texto = self
            .pagina
            .caber(Letra::Conteudo, 7.0, largura - 2.0 * RECUO, &junto);
        self.pagina
            .escrever(COLUNAS[coluna] + RECUO, y, Letra::Conteudo, 7.0, &texto);
    }

    fn paragrafo(&mut self, linhas: &[String]) {
        for linha in linhas {
            let y = self.y + 0.22;
            self.pagina
                .escrever(COLUNAS[0] + RECUO, y, Letra::Conteudo, 7.0, linha);
            self.y += ALTURA_DO_TEXTO;
        }
        self.y += 0.05;
    }
}

struct Complementares {
    contribuinte: Option<String>,
    outras: String,
    tributos: String,
}

struct Endereco {
    cidade: Option<String>,
    codigos: Option<String>,
    rua: Option<String>,
}

impl Endereco {
    /// Lê `end`, usado na DPS, ou `enderNac`, do emitente.
    fn ler(pessoa: Node<'_, '_>) -> Option<Self> {
        let grupo = em(pessoa, "end").or_else(|| em(pessoa, "enderNac"))?;
        let nacional = em(grupo, "endNac").unwrap_or(grupo);
        let (cidade, codigos) = if let Some(exterior) = em(grupo, "endExt") {
            (
                juntar(
                    [
                        texto_em(exterior, "xCidade"),
                        texto_em(exterior, "xEstProvReg"),
                    ],
                    " / ",
                ),
                texto_em(exterior, "cEndPost"),
            )
        } else {
            let codigo = texto_em(nacional, "cMun");
            let cep = texto_em(nacional, "CEP").map(|t| mascara(&t, "##.###-###"));
            let cidade = codigo.as_deref().and_then(|c| {
                juntar(
                    [municipio(c).map(String::from), uf(c).map(String::from)],
                    " / ",
                )
            });
            (cidade, juntar([codigo, cep], " / "))
        };
        let rua = juntar(
            ["xLgr", "nro", "xCpl", "xBairro"].map(|nome| texto_em(grupo, nome)),
            ", ",
        );
        Some(Self {
            cidade,
            codigos,
            rua,
        })
    }
}

/// Segue um caminho de campos, como `valores/trib/tribFed`.
fn em<'a, 'i>(no: Node<'a, 'i>, caminho: &str) -> Option<Node<'a, 'i>> {
    caminho.split('/').try_fold(no, filho)
}

fn texto_em(no: Node<'_, '_>, caminho: &str) -> Option<String> {
    let texto = em(no, caminho)?.text()?.trim();
    (!texto.is_empty()).then(|| texto.to_string())
}

/// Descrição do código, ou o próprio código se ele não estiver na tabela.
fn codigo(no: Node<'_, '_>, caminho: &str) -> Option<String> {
    let valor = texto_em(no, caminho)?;
    let campo = caminho.rsplit('/').next().unwrap_or(caminho);
    Some(descricao(campo, &valor).map_or(valor, String::from))
}

fn valor(no: Node<'_, '_>, caminho: &str) -> Option<Centavos> {
    Centavos::do_xml(&texto_em(no, caminho)?)
}

fn reais(no: Node<'_, '_>, caminho: &str) -> Option<String> {
    valor(no, caminho).map(em_reais)
}

fn percentual(no: Node<'_, '_>, caminho: &str) -> Option<String> {
    texto_em(no, caminho).map(|t| format!("{}%", t.replace('.', ",")))
}

/// Ausente só se todos estiverem ausentes.
fn somar(valores: &[Option<Centavos>]) -> Option<Centavos> {
    let presentes: Vec<i64> = valores.iter().flatten().map(|v| v.0).collect();
    (!presentes.is_empty()).then(|| Centavos(presentes.iter().sum()))
}

fn em_reais(valor: Centavos) -> String {
    let centavos = valor.0.unsigned_abs();
    let inteiro = (centavos / 100).to_string();
    let mut com_pontos = String::new();
    for (i, digito) in inteiro.chars().enumerate() {
        if i > 0 && (inteiro.len() - i).is_multiple_of(3) {
            com_pontos.push('.');
        }
        com_pontos.push(digito);
    }
    let sinal = if valor.0 < 0 { "-" } else { "" };
    format!("R$ {sinal}{com_pontos},{:02}", centavos % 100)
}

/// Junta o que existir.
fn juntar<const N: usize>(partes: [Option<String>; N], separador: &str) -> Option<String> {
    let presentes: Vec<String> = partes.into_iter().flatten().collect();
    (!presentes.is_empty()).then(|| presentes.join(separador))
}

/// Como `juntar`, mas marca com traço o que falta, para não trocar um valor pelo outro.
fn lado_a_lado<const N: usize>(partes: [Option<String>; N]) -> Option<String> {
    partes
        .iter()
        .any(Option::is_some)
        .then(|| partes.map(|p| p.unwrap_or_else(traco)).join(" / "))
}

/// Troca cada `#` por um caractere. Texto de outro tamanho sai como veio.
fn mascara(texto: &str, modelo: &str) -> String {
    if texto.chars().count() != modelo.matches('#').count() {
        return texto.to_string();
    }
    let mut letras = texto.chars();
    modelo
        .chars()
        .filter_map(|c| if c == '#' { letras.next() } else { Some(c) })
        .collect()
}

fn telefone(texto: &str) -> String {
    match texto.len() {
        10 => mascara(texto, "(##) ####-####"),
        11 => mascara(texto, "(##) #####-####"),
        _ => texto.to_string(),
    }
}

fn data(no: Node<'_, '_>, caminho: &str) -> Option<String> {
    let texto = texto_em(no, caminho)?;
    let dia = chrono::NaiveDate::parse_from_str(texto.get(..10)?, "%Y-%m-%d").ok()?;
    Some(dia.format("%d/%m/%Y").to_string())
}

/// Mantém a hora escrita na nota, sem converter o fuso.
fn data_e_hora(no: Node<'_, '_>, caminho: &str) -> Option<String> {
    let texto = texto_em(no, caminho)?;
    let quando =
        chrono::NaiveDateTime::parse_from_str(texto.get(..19)?, "%Y-%m-%dT%H:%M:%S").ok()?;
    Some(quando.format("%d/%m/%Y %H:%M:%S").to_string())
}

fn largura_de(colunas: usize) -> f32 {
    COLUNAS[colunas - 1] - COLUNAS[0] + LARGURA_DA_COLUNA
}

fn traco() -> String {
    "-".into()
}

#[cfg(test)]
mod testes;
