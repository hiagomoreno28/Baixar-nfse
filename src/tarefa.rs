//! Trabalho demorado em outra thread, para a janela não travar.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui::Context;

use crate::erro::{Erro, Resultado};

pub struct Tarefa<T>(Receiver<Resultado<T>>);

/// Acorda a janela quando a thread termina, mesmo que ela tenha falhado.
struct Acordar(Context);

impl Drop for Acordar {
    fn drop(&mut self) {
        self.0.request_repaint();
    }
}

impl<T: Send + 'static> Tarefa<T> {
    pub fn nova(ctx: &Context, fazer: impl FnOnce() -> Resultado<T> + Send + 'static) -> Self {
        let (envia, recebe) = channel();
        let acordar = Acordar(ctx.clone());
        std::thread::spawn(move || {
            // Declarado antes do envio: solta por último, com o resultado já entregue.
            let _acordar = acordar;
            // A tela pode ter desistido desta tarefa.
            let _ = envia.send(fazer());
        });
        Self(recebe)
    }
}

/// Entrega o resultado uma vez, quando a tarefa termina, e esvazia o lugar dela.
pub fn terminou<T>(tarefa: &mut Option<Tarefa<T>>) -> Option<Resultado<T>> {
    let resultado = match tarefa.as_ref()?.0.try_recv() {
        Ok(resultado) => resultado,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Err(Erro::Interno),
    };
    *tarefa = None;
    Some(resultado)
}
