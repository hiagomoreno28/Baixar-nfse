//! Certificado e conexão de verdade, no Windows, com certificado fictício e um Portal local.
//! Precisa da preparação que está em `.github/workflows/testes.yml`, por isso fica `ignored`.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::time::Duration;

use baixar_nfse::baixador::{self, Fim, Pedido};
use baixar_nfse::certificado;
use baixar_nfse::erro::Erro;
use baixar_nfse::modelo::*;
use baixar_nfse::portal::{Portal, PortalNacional};

#[test]
#[ignore = "precisa do Portal local"]
fn importa_o_certificado_e_baixa_uma_nota() {
    let pasta = PathBuf::from(std::env::var("CERTIFICADOS_DE_TESTE").unwrap());
    let pfx = pasta.join("empresa.pfx");

    assert!(matches!(
        certificado::importar(&pfx, "errada"),
        Err(Erro::SenhaIncorreta)
    ));
    assert!(matches!(
        certificado::importar(Path::new(&pasta.join("empresa.crt")), "teste"),
        Err(Erro::CertificadoInvalido)
    ));

    let certificado = certificado::importar(&pfx, "teste").unwrap();
    assert_eq!(certificado.empresa, "PADARIA MODELO LTDA");
    assert_eq!(certificado.cnpj.0, "99999001000100");
    assert!(certificado::listar().unwrap().contains(&certificado));

    let portal = PortalNacional {
        endereco: "https://localhost:8443",
        certificado: certificado.clone(),
    };
    let ocupado = portal.consultar(&certificado.cnpj, 99);
    assert!(
        matches!(&ocupado, Err(Erro::PortalPediuPausa(Some(e))) if *e == Duration::from_secs(7)),
        "{ocupado:?} {certificado:?}"
    );

    let principal = tempfile::tempdir().unwrap();
    let pedido = Pedido {
        pasta_principal: principal.path().into(),
        empresa: Pessoa {
            documento: certificado.cnpj,
            nome: certificado.empresa,
        },
        competencia: Competencia { ano: 2026, mes: 11 },
        notas: FiltroNotas::Tomadas,
        arquivos: Arquivos::Xml,
    };
    let (envia, _recebe) = mpsc::channel();
    let fim = baixador::baixar(&portal, &pedido, &envia, &AtomicBool::new(false)).unwrap();
    assert!(matches!(fim, Fim::Concluido { notas, .. } if notas.len() == 1));
    assert!(
        principal
            .path()
            .join("PADARIA MODELO LTDA - 99999001000100")
            .join("2026-11")
            .join("Tomadas")
            .join("NFSe 512 - Contábil Amostra S-S.xml")
            .is_file()
    );
}

#[test]
#[ignore = "diagnóstico"]
fn diagnostico() {
    let pasta = PathBuf::from(std::env::var("CERTIFICADOS_DE_TESTE").unwrap());
    let certificado = certificado::importar(&pasta.join("empresa.pfx"), "teste").unwrap();
    let portal = PortalNacional { endereco: "https://localhost:8443", certificado: certificado.clone() };
    println!("RESULTADO {:?}", portal.consultar(&certificado.cnpj, 99));
}
