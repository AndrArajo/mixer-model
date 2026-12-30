//! Item 8.55: a opção que o motor dá vira a linha pronta.

use motor::{
    camadas::Config,
    contrato::Registro,
    linha::{Linha, areas, pronta},
};

fn com(linha: &str, passo: usize, saida: &str) -> Option<String> {
    let r = Registro::de(&Config::padrao());
    let l = Linha::ler(linha, &r).unwrap();
    pronta(&l, passo, saida, &r).map(|l| l.escrever(&r))
}

#[test]
fn a_saida_vira_linha() {
    let l = "simular em \"capa\": mover z=1; engrossar ate=3";
    for (passo, saida, certa) in [
        (
            1,
            "ate=1.86 passa (anda até 1.26 mm)",
            "simular em \"capa\": mover z=1; engrossar ate=1.86",
        ),
        (
            0,
            "engrossar \"capa\" ate=1.2 antes",
            "simular em \"capa\": engrossar ate=1.2; mover z=1; engrossar ate=3",
        ),
    ] {
        assert_eq!(com(l, passo, saida).as_deref(), Some(certa), "{saida}");
    }
    let l = "em \"capa\": separar corte=plano";
    assert_eq!(
        com(l, 0, "corte=curvo, que segue a borda da área, sem pinos").as_deref(),
        Some("em \"capa\": separar corte=curvo")
    );
    assert_eq!(
        com(l, 0, "peca=Figura.corpo").as_deref(),
        Some("em \"capa\": separar corte=plano peca=Figura.corpo")
    );
    let r = com(l, 0, "consertar quais=seguros antes").unwrap();
    assert!(r.starts_with("consertar "), "{r}");
    let r = Registro::de(&Config::padrao());
    let l = Linha::ler("em tudo: mover z=1", &r).unwrap();
    let p = |s: &str| pronta(&l, 0, s, &r).map(|l| l.passos[0].campos.clone());
    assert_eq!(p("a=sim b=\"x y\" c=[1,2]").unwrap().len(), 4);
    assert_eq!(p("a=não").unwrap()["a"], false);
}

#[test]
fn o_que_depende_da_pessoa_fica_de_fora() {
    let l = "em \"capa\" onde parede < 1: mover z=1";
    for (passo, saida) in [
        (0, "uma área menor, que não encoste na superfície da frente"),
        (0, "engrossar \"capa\" ate=1.2 antes"),
        (0, "outra coisa antes"),
        (0, "ate= ;"),
        (0, "ver a área: \"abc"),
        (3, "ate=1"),
    ] {
        assert_eq!(com(l, passo, saida), None, "{saida}");
    }
}

#[test]
fn acha_as_areas_escritas() {
    let l = "em \"mão\" onde em “braço”: mover z=1";
    let a = areas(l);
    let ditas: Vec<&str> = a.iter().map(|a| &l[a.1.clone()]).collect();
    assert_eq!(ditas, ["mão", "braço"]);
    assert_eq!(a[1].0, "braço");
    assert!(areas("em \"mão").is_empty());
}
