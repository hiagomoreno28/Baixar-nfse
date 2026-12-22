use super::*;

const NOTA: &str = include_str!("../../tests/exemplos/nota.xml");

fn textos(xml: &str) -> Vec<String> {
    montar(xml.as_bytes(), Situacao::Normal, |d| {
        assert!(d.y <= FIM_DA_PAGINA + 0.1, "passou da página: {}", d.y);
        Ok(d.pagina.textos().into_iter().map(String::from).collect())
    })
    .unwrap()
}

/// Conteúdo que vem logo depois do título.
fn campo<'t>(textos: &'t [String], titulo: &str) -> &'t str {
    let onde = textos.iter().position(|t| t == titulo);
    &textos[onde.unwrap_or_else(|| panic!("falta o campo {titulo}")) + 1]
}

/// Para olhar o resultado: `PDF_DE_TESTE=/tmp cargo test --lib danfse`.
fn guardar(nome: &str, pdf: &[u8]) {
    if let Some(pasta) = std::env::var_os("PDF_DE_TESTE") {
        std::fs::write(std::path::Path::new(&pasta).join(nome), pdf).unwrap();
    }
}

#[test]
fn cada_valor_vem_do_xml() {
    let t = textos(NOTA);
    for (titulo, esperado) in [
        ("NÚMERO DA NFS-e", "512"),
        ("COMPETÊNCIA DA NFS-e", "30/11/2026"),
        ("DATA E HORA DA EMISSÃO DA NFS-e", "02/12/2026 09:31:07"),
        ("SITUAÇÃO DA NFS-e", "NFS-e Gerada"),
        ("CNPJ / CPF / NIF", "99.999.006/0001-00"),
        ("Telefone", "(62) 3333-0000"),
        ("Nome / Nome Empresarial", "Contábil Amostra S/S"),
        ("Código IBGE / CEP", "5208707 / 74.000-000"),
        ("Endereço", "Rua Fictícia, 100, Sala 2, Centro"),
        ("Código de Tributação Nacional / Municipal", "17.19.01"),
        ("Código da NBS", "1.1302.21.00"),
        ("Local da Prestação / Sigla UF / País", "Goiânia / GO / BR"),
        ("BC ISSQN", "R$ 1.450,00"),
        ("Alíquota Aplicada", "2,00%"),
        ("ISSQN Apurado", "R$ 29,00"),
        ("IRRF", "R$ 21,75"),
        ("Contribuição Previdenciária - Retida", "-"),
        ("Contribuições Sociais - Retidas", "R$ 67,43"),
        ("PIS - Débito Apuração Própria", "R$ 9,43"),
        ("COFINS - Débito Apuração Própria", "R$ 43,50"),
        ("CST / cClassTrib", "200 / 200052"),
        ("Ajustes da Base de Cálculo", "R$ 81,93"),
        ("Base de Cálculo Após Ajustes", "R$ 1.368,07"),
        (
            "Red. Alíquota IBS / Red. Alíquota CBS",
            "30,00% / 30,00% / 30,00%",
        ),
        ("Valor Apurado Estadual - IBS", "R$ 0,96"),
        ("Valor Total Apurado - CBS", "R$ 8,62"),
        ("VALOR DA OPERAÇÃO / SERVIÇO", "R$ 1.450,00"),
        ("Total das Retenções (ISSQN / Federais)", "R$ 89,18"),
        ("VALOR LÍQUIDO DA NFS-e", "R$ 1.360,82"),
        ("Total do IBS/CBS", "R$ 9,58"),
        ("VALOR LÍQUIDO DA NFS-e + IBS/CBS", "R$ 1.360,82"),
        ("Descrição do Serviço", "Honorários contábeis de novembro"),
    ] {
        assert_eq!(campo(&t, titulo), esperado, "{titulo}");
    }
    let tem = |texto: &str| t.iter().any(|x| x.contains(texto));
    assert!(tem("O DESTINATÁRIO É O PRÓPRIO TOMADOR"));
    assert!(tem("INTERMEDIÁRIO DA OPERAÇÃO NÃO IDENTIFICADO"));
    assert!(tem("Inf. Cont.: Vencimento dia 10"));
    assert!(tem("Federais: 13,45%; Estaduais: 0,00%; Municipais: 2,00%"));
    assert!(tem("Inhumas / GO"));
    assert!(!tem("SIMPLES NACIONAL"), "o prestador não é optante");
}

#[test]
fn pis_e_cofins_retidos_entram_na_soma() {
    let xml = NOTA.replace(
        "<tpRetPisCofins>3</tpRetPisCofins>",
        "<tpRetPisCofins>1</tpRetPisCofins>",
    );
    let t = textos(&xml);
    assert_eq!(campo(&t, "Contribuições Sociais - Retidas"), "R$ 120,36");
    assert_eq!(campo(&t, "PIS - Débito Apuração Própria"), "R$ 0,00");
    assert_eq!(campo(&t, "COFINS - Débito Apuração Própria"), "R$ 0,00");
}

#[test]
fn linhas_de_pis_e_cofins_acabam_em_2026() {
    let t = textos(&NOTA.replace("2026-11-30", "2027-01-31"));
    assert!(!t.iter().any(|x| x.starts_with("PIS - Débito")));
}

#[test]
fn nota_sem_ibs_cbs_usa_o_liquido_comum() {
    let (antes, resto) = NOTA.split_once("    <IBSCBS>").unwrap();
    let (_, depois) = resto.split_once("</IBSCBS>").unwrap();
    let t = textos(&format!("{antes}{depois}"));
    assert_eq!(campo(&t, "VALOR LÍQUIDO DA NFS-e + IBS/CBS"), "R$ 1.360,82");
    assert_eq!(campo(&t, "Total do IBS/CBS"), "-");
    assert_eq!(campo(&t, "Ajustes da Base de Cálculo"), "-");
}

#[test]
fn servico_sem_issqn_so_tem_o_aviso() {
    let t = textos(&NOTA.replace("171901", "990101"));
    assert!(
        t.iter()
            .any(|x| x.contains("OPERAÇÃO NÃO SUJEITA AO ISSQN"))
    );
    assert!(!t.iter().any(|x| x == "BC ISSQN"));
    assert!(!t.iter().any(|x| x.starts_with("Município: ")));
}

/// Pior caso: tudo preenchido e textos no tamanho máximo do leiaute.
#[test]
fn nota_cheia_cabe_em_uma_pagina() {
    let longo = "Serviço de exemplo com palavras variadas e números 123. ".repeat(40);
    let toma = NOTA
        .split_once("<toma>")
        .and_then(|(_, r)| r.split_once("</toma>"))
        .unwrap()
        .0;
    let xml = NOTA
        .replace("Honorários contábeis de novembro", &longo)
        .replace("Vencimento dia 10", &longo)
        .replace("<indDest>0</indDest>", "<indDest>1</indDest>")
        .replace("<opSimpNac>1</opSimpNac>", "<opSimpNac>3</opSimpNac>")
        .replace(
            "</toma>",
            &format!("</toma><dest>{toma}</dest><interm>{toma}</interm>"),
        )
        .replace(
            "<infoCompl>",
            "<infoCompl><docRef>Contrato 77</docRef><xPed>PED-9</xPed>",
        );
    let t = textos(&xml);
    let tem = |texto: &str| t.iter().any(|x| x.contains(texto));
    // O texto livre é cortado, mas o resto das informações aparece inteiro.
    assert!(tem("... | Doc. Ref.: Contrato 77 | Núm. Ped.: PED-9"));
    assert!(tem("Municipais: 2,00%"));
    assert!(tem("SIMPLES NACIONAL"));
    guardar(
        "cheia.pdf",
        &gerar(xml.as_bytes(), Situacao::Normal).unwrap(),
    );
}

#[test]
fn gera_o_pdf_com_e_sem_marca() {
    for (nome, situacao) in [
        ("normal.pdf", Situacao::Normal),
        ("cancelada.pdf", Situacao::Cancelada),
        ("substituida.pdf", Situacao::Substituida),
    ] {
        let pdf = gerar(NOTA.as_bytes(), situacao).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        guardar(nome, &pdf);
    }
}

#[test]
fn formata_valores_e_documentos() {
    assert_eq!(em_reais(Centavos(123_456_789)), "R$ 1.234.567,89");
    assert_eq!(em_reais(Centavos(5)), "R$ 0,05");
    assert_eq!(em_reais(Centavos(-100_000)), "R$ -1.000,00");
    assert_eq!(
        mascara("12ABC34501DE35", "##.###.###/####-##"),
        "12.ABC.345/01DE-35"
    );
    assert_eq!(mascara("123", "##.###"), "123");
}
