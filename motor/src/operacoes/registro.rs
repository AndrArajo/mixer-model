//! A lista das operações do motor, na ordem em que o manual as mostra.

use crate::contrato::Registro;

/// Escreve o contrato de uma operação: nome, para que serve, o que altera, o que exige
/// e o limite em mm. O resto do corpo são os métodos dela.
macro_rules! operacao {
    ($tipo:ty: $nome:literal, $diz:literal, [$($serve:literal),+ $(,)?],
     altera [$($altera:expr),+], exige [$($exige:expr),*], ate $max:expr; $($corpo:item)+) => {
        impl Operacao for $tipo {
            const NOME: &'static str = $nome;
            const DESCRICAO: &'static str = $diz;
            const SERVE_PARA: &'static [&'static str] = &[$($serve),+];
            const ALTERA: &'static [Dado] = &[$($altera),+];
            const EXIGE: &'static [crate::contrato::Exigencia] = &[$($exige),*];
            const MUDANCA_MAX_MM: f64 = $max;
            $($corpo)+
        }
    };
}
pub(crate) use operacao;

/// Põe todas as operações do motor no registro. `escalar` é a primeira de todas.
pub fn registrar(r: &mut Registro) {
    r.registrar::<super::Escalar>();
    r.registrar::<super::mover::Girar>();
    r.registrar::<super::mover::Puxar>();
    r.registrar::<super::mover::Inflar>();
    r.registrar::<super::mover::Transformar>();
    r.registrar::<super::traco::Tracar>();
    r.registrar::<super::espelhar::Espelhar>();
    r.registrar::<super::espelhar::EspelharRegiao>();
    r.registrar::<super::copiar::CopiarSuperficie>();
    r.registrar::<super::copiar::CopiarCor>();
    r.registrar::<super::pecas::Duplicar>();
    r.registrar::<super::pecas::Juntar>();
    r.registrar::<super::pecas::Separar>();
    r.registrar::<super::pecas::ApagarPeca>();
    r.registrar::<super::pecas::Renomear>();
    r.registrar::<super::pecas::Parentear>();
    r.registrar::<super::pecas::Agrupar>();
    r.registrar::<super::pecas::MudarOrigem>();
    r.registrar::<super::pecas::AplicarTransformacao>();
    r.registrar::<super::pecas::Alinhar>();
    r.registrar::<super::pecas::ApoiarNoChao>();
    r.registrar::<super::pecas::Esconder>();
    r.registrar::<super::pecas::TravarPeca>();
    r.registrar::<super::criar::Criar>();
    r.registrar::<super::por_formula::PecaFormula>();
    r.registrar::<super::por_formula::JuntarFormula>();
    r.registrar::<super::por_formula::TrocarMedida>();
    r.registrar::<super::por_formula::EsculpirCasca>();
    r.registrar::<super::por_formula::VirarMalha>();
    r.registrar::<super::volume::Extrudar>();
    r.registrar::<super::volume::InserirFace>();
    r.registrar::<super::volume::Chanfrar>();
    r.registrar::<super::volume::DarEspessura>();
    r.registrar::<super::volume::LigarBordas>();
    r.registrar::<super::volume::Preencher>();
    r.registrar::<super::volume::Envoltoria>();
    r.registrar::<super::corte::CortarPlano>();
    r.registrar::<super::corte::CortarLinha>();
    r.registrar::<super::corte::LigarVertices>();
    r.registrar::<super::corte::Subdividir>();
    r.registrar::<super::corte::VirarAresta>();
    r.registrar::<super::corte::Rasgar>();
    r.registrar::<super::corte::Simetrizar>();
    r.registrar::<super::arrumar::UnirPorDistancia>();
    r.registrar::<super::desencostar::Desencostar>();
    r.registrar::<super::arrumar::Limpar>();
    r.registrar::<super::arrumar::Colapsar>();
    r.registrar::<super::arrumar::Dissolver>();
    r.registrar::<super::arrumar::Apagar>();
    r.registrar::<super::normais::Normais>();
    r.registrar::<super::sobras::ApagarCascasPequenas>();
    r.registrar::<super::sobras::RemoverFragmentos>();
    r.registrar::<super::arrumar::PreencherBuracos>();
    r.registrar::<super::superficie::Suavizar>();
    r.registrar::<super::superficie::Achatar>();
    r.registrar::<super::superficie::Sombrear>();
    r.registrar::<super::superficie::ArestaViva>();
    r.registrar::<super::pilha::Modificar>();
    r.registrar::<super::repetir::Espelho>();
    r.registrar::<super::repetir::Repetir>();
    r.registrar::<super::subdividir_liso::SubdividirLiso>();
    r.registrar::<super::deformar::DeslocarPorImagem>();
    r.registrar::<super::deformar::Projetar>();
    r.registrar::<super::deformar::Gaiola>();
    r.registrar::<super::deformar::Dobrar>();
    r.registrar::<super::deformar::Torcer>();
    r.registrar::<super::deformar::Afunilar>();
    r.registrar::<super::deformar::SeguirCurva>();
    r.registrar::<super::entrada::AplicarPosicoes>();
    r.registrar::<super::entrada::MoverVerticesNpz>();
    r.registrar::<super::entrada::TransferirPosicoesEscala>();
    r.registrar::<super::entrada::SubstituirMalhaNpz>();
    r.registrar::<super::entrada::InserirCascaNpz>();
    r.registrar::<super::entrada::ApagarFacesPontos>();
    r.registrar::<super::entrada::AplicarEscultura>();
    r.registrar::<super::entrada::Trazer>();
    r.registrar::<super::solidos::AdicionarForma>();
    r.registrar::<super::solidos::RemoverForma>();
    r.registrar::<super::solidos::Booleana>();
    r.registrar::<super::solidos::Dividir>();
    r.registrar::<super::solidos::FecharNpz>();
    r.registrar::<super::destacar::Destacar>();
    r.registrar::<super::repartir::SepararPecas>();
    r.registrar::<super::repartir::SepararAcimaDeZ>();
    r.registrar::<super::repartir::TransferirVolume>();
    r.registrar::<super::repartir::EscolherMesa>();
    r.registrar::<super::encaixar::Pinos>();
    r.registrar::<super::encaixar::RefazerFaceNpz>();
    r.registrar::<super::encaixar::AssentarSuperficieNpz>();
    r.registrar::<super::trocas::AchatarBase>();
    r.registrar::<super::trocas::GravarNpz>();
    r.registrar::<super::logo::GravarLogo>();
    r.registrar::<super::trocas::TrocarBaseNpz>();
    r.registrar::<super::trocas::TrocarTampaNpz>();
    r.registrar::<super::trocas::TrocarPecaNpz>();
    r.registrar::<super::refazer::RemeshVoxel>();
    r.registrar::<super::refazer::Decimar>();
    r.registrar::<super::furos::RepararFuros>();
    r.registrar::<super::furos::RefinarTampa>();
    r.registrar::<super::furos::CosturarNpz>();
    r.registrar::<super::furos::RemendarLocal>();
    r.registrar::<super::furos::LimparIntersecoes>();
    r.registrar::<super::alisar::FairingLocal>();
    r.registrar::<super::alisar::EmendaTuboSmin>();
    r.registrar::<super::parede::Engrossar>();
    r.registrar::<super::parede::Casca>();
    r.registrar::<super::vao::FecharSdf>();
    r.registrar::<super::vao::Fresta>();
}
