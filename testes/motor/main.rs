//! Testes unitários do motor: formas pequenas com resposta conhecida, sem modelo
//! de cliente. As provas com as figuras reais ficam em `motor/tests`.

mod apoio;
mod area;
mod arquivos;
#[path = "../comum.rs"]
mod comum;
mod configuracao;
mod escultura;
mod externo;
mod formula;
mod geometria;
mod imagem;
mod medir;
mod montagem;
mod operacoes;
mod pedido;
mod versoes;

// O que um teste pega de outro vem pelo nome curto, sem a pasta.
use apoio::{boneco, oficina};
use externo::plugin;
use montagem::{entre, logo};
use operacoes::{blender, entre_pecas::destacar, solido::vao};
use versoes::{pedir, problemas};
