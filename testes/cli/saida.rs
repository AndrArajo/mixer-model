//! Testes do código de saída.

use crate::saida::{Falha, Saida};

fn fim(r: impl Into<Saida>) -> (u8, bool) {
    let s: Saida = r.into();
    assert_eq!(s.texto, "x");
    (s.codigo, s.erro)
}

#[test]
fn cada_fim_tem_o_seu_codigo() {
    let x = || "x".to_owned();
    // Quem só mede não tem recusa: o que falha é erro.
    assert_eq!(fim(Ok::<_, String>(x())), (0, false));
    assert_eq!(fim(Err::<String, _>(x())), (2, true));
    // Nos outros, a recusa é uma coisa, e o erro de uso ou de configuração é outra.
    assert_eq!(fim(Ok::<_, Falha>(x())), (0, false));
    assert_eq!(fim(Err::<String, _>(Falha::Nao(x()))), (1, true));
    assert_eq!(fim(Err::<String, _>(Falha::from(x()))), (2, true));
    // A lista com o que impede não passa, mas não é um erro do comando.
    assert_eq!(fim(Ok::<_, Falha>((x(), true))), (0, false));
    assert_eq!(fim(Ok::<_, Falha>((x(), false))), (1, false));
}
