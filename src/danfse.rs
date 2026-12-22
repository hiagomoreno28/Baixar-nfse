//! PDF da nota no modelo do Anexo I da Nota Técnica 008, versão 1.03.01.

use crate::erro::Resultado;
use crate::modelo::Situacao;

/// Recebe o XML inteiro porque o modelo usa mais campos do que `Nota` guarda.
/// Cancelada ou substituída sai com marca d'água.
pub fn gerar(_xml: &[u8], _situacao: Situacao) -> Resultado<Vec<u8>> {
    todo!("etapa 3")
}
