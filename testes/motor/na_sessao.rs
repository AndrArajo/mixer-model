//! As operações da edição básica pedidas como o usuário pede: um plano na sessão, com a
//! área, a folga e a conferência inteira. O resultado de cada conta fica nos outros
//! arquivos; aqui se vê que o pedido certo passa e que o resto da peça fica parado.

use crate::{
    blender::{npy, npz},
    comum::Pasta,
    oficina::{abertos, caixa, fazer, grupo, perto},
    versoes::ficha,
};
use glam::DVec3;
use motor::{
    Cena, arquivos, formas,
    plano::Plano,
    prontas,
    regiao::{Regiao, gravar_regioes},
    selecao::Modo,
    sessao::Sessao,
    trabalho::Trabalho,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct Mesa {
    pasta: Pasta,
    antes: Cena,
    s: Sessao,
}

impl Mesa {
    fn nova(nome: &str, cena: &Cena) -> Self {
        Self::com_grupo(nome, cena, None)
    }

    /// O mesmo, com um grupo guardado com o nome "a".
    fn com_grupo(nome: &str, cena: &Cena, grupo: Option<Regiao>) -> Self {
        let pasta = Pasta::nova(nome);
        let t = Trabalho::criar(&pasta.0.join("t"), ficha(), cena).unwrap();
        if let Some(g) = grupo {
            let l = BTreeMap::from([("a".to_owned(), g)]);
            gravar_regioes(&pasta.0.join("t/regioes.json"), &l).unwrap();
        }
        Self {
            pasta,
            antes: cena.clone(),
            s: Sessao::abrir(t).unwrap(),
        }
    }

    /// A figura nova, ou por que ela não veio.
    fn pedir(&mut self, op: &Value) -> Result<Cena, String> {
        let p = Plano::ler(&json!({"operacoes": [op]}))?;
        let r = self.s.ensaiar(&[p])?.remove(0)?;
        r.cena.ok_or(r.motivos.join("; "))
    }

    fn passa(&mut self, op: Value) -> Cena {
        self.pedir(&op).unwrap_or_else(|e| panic!("{op}: {e}"))
    }

    fn recusa(&mut self, op: Value, diz: &str) {
        match self.pedir(&op) {
            Ok(_) => panic!("{op}: passou, e devia dizer \"{diz}\""),
            Err(e) => assert!(e.contains(diz), "{op}: \"{e}\" devia dizer \"{diz}\""),
        }
    }

    fn tabela(&self, nome: &str, v: Value) -> String {
        let l: BTreeMap<String, Value> = serde_json::from_value(v).unwrap();
        npz(&self.pasta.0.join(nome), &l);
        self.pasta.em(nome)
    }
}

fn bola() -> Cena {
    Cena::de("Bola", formas::esfera([0.0; 3], 20.0, 4))
}

/// Uma área em bola no topo da peça, com a queda dentro dela.
fn topo() -> Value {
    json!({"tipo": "esfera", "centro": [0, 0, 20], "raio": 9, "nucleo": 0.3})
}

#[test]
fn mudar_uma_area_deixa_o_resto_parado() {
    let c = bola();
    let mut m = Mesa::nova("sessao-area", &c);
    for op in [
        json!({"op": "girar", "graus": 10, "eixo": "z"}),
        json!({"op": "puxar", "vetor": [0, 0, 1]}),
        json!({"op": "escalar", "fator": 1.1}),
        json!({"op": "inflar", "mm": 0.4}),
        json!({"op": "suavizar", "iteracoes": 5}),
        json!({"op": "achatar", "intensidade": 0.5}),
        json!({"op": "torcer", "graus": 10}),
        json!({"op": "afunilar", "fator": 0.95}),
    ] {
        let mut op = op;
        op["regiao"] = topo();
        let d = m.passa(op.clone());
        let par = c.objetos[0].malha.posicoes.iter();
        let mut mexidos = 0;
        for (p, q) in par.zip(&d.objetos[0].malha.posicoes) {
            let longe = DVec3::from(p.map(f64::from)).distance(DVec3::Z * 20.0) > 9.0;
            assert!(p == q || !longe, "{op}: mexeu em {p:?}");
            mexidos += usize::from(p != q);
        }
        assert!(mexidos > 20, "{op}: só {mexidos}");
    }
    let mut longe = json!({"op": "inflar", "mm": 0.4, "regiao": topo()});
    longe["regiao"]["centro"] = json!([0, 0, 90]);
    assert!(m.pedir(&longe).is_err());
    m.recusa(
        json!({"op": "puxar", "vetor": [0, 0, 1]}),
        "falta dizer a zona",
    );
    m.recusa(
        json!({"op": "achatar", "intensidade": 3, "regiao": topo()}),
        "fora do limite",
    );
}

#[test]
fn arrumar_a_malha_passa_pela_conferencia() {
    // Uma bola inteira, com uma lasca solta ao lado e furos na outra ponta da mesa.
    let lasca = formas::esfera([30.0, 0.0, 0.0], 1.5, 1);
    let furada = {
        let mut f = formas::malha_furada();
        f.posicoes.iter_mut().for_each(|p| p[1] += 50.0);
        f
    };
    let c = Cena::de(
        "Peça",
        formas::juntar(&[formas::esfera([0.0; 3], 20.0, 3), lasca, furada]),
    );
    let mut m = Mesa::nova("sessao-arrumar", &c);
    let antes = c.objetos[0].malha.triangulos.len();
    let faces = |c: &Cena| c.objetos[0].malha.triangulos.len();
    let sem_lasca = antes - 80;
    let d = m.passa(json!({"op": "apagar_cascas_pequenas", "max_faces": 100,
                           "max_tamanho_mm": 5, "zona": "tudo"}));
    assert_eq!(faces(&d), sem_lasca);
    let d = m.passa(json!({"op": "remover_fragmentos", "volume_min_mm3": 50, "zona": "tudo"}));
    assert_eq!(faces(&d), sem_lasca);
    let d = m.passa(json!({"op": "preencher_buracos", "max_perimetro_mm": 60, "zona": "tudo"}));
    assert!(faces(&d) > antes);
    // Juntar num ponto uma área curva puxa a superfície em volta: isso não passa.
    let zona = json!({"tipo": "esfera", "centro": [0, 0, 20], "raio": 6});
    m.recusa(
        json!({"op": "colapsar", "zona": zona}),
        "mudou fora da zona",
    );
    m.recusa(json!({"op": "colapsar"}), "falta dizer a zona");

    // Os cantos soltos de cada face se juntam num só; um cubo dividido perde o que é plano.
    let mut solto = formas::cubo(20.0);
    let cantos = solto.triangulos.iter().flatten();
    solto.posicoes = cantos.map(|&v| solto.posicoes[v as usize]).collect();
    solto.triangulos = (0..12).map(|f| [f * 3, f * 3 + 1, f * 3 + 2]).collect();
    let mut m = Mesa::nova("sessao-solto", &Cena::de("Cubo", solto));
    for op in [
        json!({"op": "unir_por_distancia", "mm": 0.001, "zona": "tudo"}),
        json!({"op": "limpar", "zona": "tudo"}),
    ] {
        let d = m.passa(op);
        assert_eq!(d.objetos[0].malha.posicoes.len(), 8);
    }
    let inteiro = Cena::de("Cubo", formas::cubo(20.0));
    let dividido = fazer(&inteiro, "subdividir", &json!({"vezes": 2})).unwrap();
    let mut m = Mesa::nova("sessao-dividido", &dividido);
    let d = m.passa(json!({"op": "dissolver", "zona": "tudo"}));
    assert_eq!(d.objetos[0].malha.posicoes.len(), 8);
    // Num plano, juntar num ponto não muda a forma.
    let zona = json!({"tipo": "esfera", "centro": [0, 0, 20], "raio": 8});
    let d = m.passa(json!({"op": "colapsar", "zona": zona}));
    let n = |c: &Cena| c.objetos[0].malha.posicoes.len();
    assert!(n(&d) < n(&dividido));
    assert!((d.objetos[0].malha.medir().volume - 8000.0).abs() < 0.01);
}

#[test]
fn malha_de_fora_passa_pela_conferencia() {
    let c = Cena::de("Bola", formas::esfera([0.0; 3], 10.0, 3));
    let mut m = Mesa::nova("sessao-fora", &c);
    let v0 = &c.objetos[0].malha.posicoes;
    let t = &c.objetos[0].malha.triangulos;
    let v: Vec<[f32; 3]> = v0.iter().map(|p| [p[0], p[1], p[2] * 1.02]).collect();
    let todos: Vec<usize> = (0..v0.len()).collect();
    let pos = m.tabela("p.npz", json!({"idx": todos, "v": v, "v0": v0}));
    let co = m.tabela(
        "co.npz",
        json!({"idx": todos, "co": v, "nverts": [v0.len()]}),
    );
    let inteira = m.tabela("m.npz", json!({"V": v, "F": t}));
    let pino = formas::esfera([0.0, 0.0, 30.0], 4.0, 2);
    let casca = m.tabela("c.npz", json!({"v": pino.posicoes, "f": pino.triangulos}));
    let alto = |d: &Cena| d.objetos[0].malha.medir().maximo[2];
    for (op, z) in [
        (json!({"op": "aplicar_posicoes", "arquivo": pos}), 10.2),
        (json!({"op": "mover_vertices_npz", "arquivo": co}), 10.2),
        (
            json!({"op": "transferir_posicoes_escala", "arquivo": pos, "pivo": [0, 0, 0]}),
            10.2,
        ),
        (
            json!({"op": "substituir_malha_npz", "arquivo": inteira}),
            10.2,
        ),
        (json!({"op": "inserir_casca_npz", "arquivo": casca}), 34.0),
    ] {
        let mut op = op;
        op["zona"] = json!("tudo");
        let d = m.passa(op.clone());
        assert!((alto(&d) - z).abs() < 0.02, "{op}: {}", alto(&d));
    }
    let mut e = c.clone();
    for p in &mut e.objetos[0].malha.posicoes {
        if p[2] > 8.0 {
            p[2] += 0.5;
        }
    }
    arquivos::gravar(&e, &m.pasta.0.join("e.mixer")).unwrap();
    let d = m.passa(
        json!({"op": "aplicar_escultura", "arquivo": m.pasta.em("e.mixer"), "zona": "tudo"}),
    );
    assert!((alto(&d) - 10.5).abs() < 0.01);
    let d = m.passa(json!({"op": "trazer", "arquivo": m.pasta.em("e.mixer"),
                           "posicao": [40, 0, 0], "nome": "Outra"}));
    assert_eq!((d.objetos.len(), alto(&d)), (2, alto(&m.antes)));

    // Apagar faces declara que abre a malha; com o limite de tampa, ela fecha na hora.
    let ponto = m.pasta.0.join("p.npy");
    std::fs::write(&ponto, npy(&json!([v0[0]]))).unwrap();
    let mut op = json!({"op": "apagar_faces_pontos", "arquivo": ponto, "zona": "tudo"});
    assert!(abertos(&m.passa(op.clone()).objetos[0].malha) > 0);
    op["preencher_max_mm"] = json!(50);
    assert_eq!(abertos(&m.passa(op).objetos[0].malha), 0);
}

/// Cuidar das peças não pede área: vale para a peça dita, e a forma dela não muda.
#[test]
fn cuidar_das_pecas_dispensa_a_zona() {
    let mut c = Cena::de("Corpo", formas::cubo(10.0));
    let mut pino = motor::Objeto::novo("Pino", formas::cubo(4.0));
    pino.posicao = [20.0, 0.0, 5.0];
    c.objetos.push(pino);
    let mut m = Mesa::nova("sessao-pecas", &c);
    let onde = |c: &Cena, i: usize| c.malha_no_lugar(i).medir().minimo;
    for op in [
        json!({"op": "sombrear", "como": "liso"}),
        json!({"op": "agrupar", "grupo": "Kit"}),
        json!({"op": "esconder"}),
        json!({"op": "travar_peca"}),
        json!({"op": "mudar_origem", "para": "topo"}),
        json!({"op": "aplicar_transformacao"}),
        json!({"op": "parentear", "pai": "Corpo"}),
        json!({"op": "renomear", "nome": "Encaixe"}),
    ] {
        let mut op = op;
        op["objeto"] = json!("Pino");
        let d = m.passa(op.clone());
        for (a, b) in onde(&d, 1).iter().zip(onde(&c, 1)) {
            assert!((a - b).abs() < 1e-4, "{op}");
        }
    }
    let mut de_pino = |mut op: Value| {
        op["objeto"] = json!("Pino");
        m.passa(op)
    };
    let d = de_pino(json!({"op": "apoiar_no_chao"}));
    assert!(onde(&d, 1)[2].abs() < 1e-5);
    let d = de_pino(json!({"op": "alinhar", "eixo": "x", "lado": "meio", "com": "Corpo"}));
    assert!((onde(&d, 1)[0] + 2.0).abs() < 1e-5);
    let d = de_pino(json!({"op": "envoltoria"}));
    assert_eq!(d.objetos.len(), 3);
    let d = de_pino(json!({"op": "apagar_peca"}));
    assert_eq!(d.objetos.len(), 1);
    m.recusa(
        json!({"op": "parentear", "pai": "Corpo", "objeto": "Corpo"}),
        "parentear",
    );
}

#[test]
fn criar_volume_num_grupo_guardado() {
    let inteiro = Cena::de("Cubo", formas::cubo(20.0));
    let c = fazer(&inteiro, "subdividir", &json!({"vezes": 2})).unwrap();
    let topo = grupo(&c, Modo::Face, |p| {
        p.z > 19.9 && p.x.abs() < 5.0 && p.y.abs() < 5.0
    });
    let mut m = Mesa::com_grupo("sessao-volume", &c, Some(topo));
    let volume = |c: &Cena| c.objetos[0].malha.medir().volume;
    for (op, mm3) in [
        (json!({"op": "extrudar", "mm": 3}), 300.0),
        (json!({"op": "extrudar", "mm": -3}), -300.0),
        (json!({"op": "inserir_face", "mm": 2}), 0.0),
        // O miolo de 6 × 6 sobe 2 mm, com a rampa em volta: um tronco de pirâmide.
        (
            json!({"op": "inserir_face", "mm": 2, "altura_mm": 2}),
            2.0 / 3.0 * (100.0 + 36.0 + 60.0),
        ),
    ] {
        let mut op = op;
        op["zona"] = json!({"regiao": "a"});
        let d = m.passa(op.clone());
        let mudou = volume(&d) - volume(&c);
        assert!((mudou - mm3).abs() < 0.05, "{op}: {mudou}");
        assert_eq!(abertos(&d.objetos[0].malha), 0, "{op}");
    }
    m.recusa(
        json!({"op": "extrudar", "mm": -19.5, "zona": {"regiao": "a"}}),
        "afinou a parede",
    );

    let bordas = grupo(&inteiro, Modo::Aresta, |p| {
        p.z > 19.9 && p.x.abs() + p.y.abs() > 1.0
    });
    let mut m = Mesa::com_grupo("sessao-chanfro", &inteiro, Some(bordas));
    let d = m.passa(json!({"op": "chanfrar", "mm": 1, "zona": {"regiao": "a"}}));
    assert!(volume(&d) < volume(&inteiro) && volume(&d) > 0.98 * volume(&inteiro));
}

#[test]
fn chapa_vira_parede_e_furo_fecha() {
    let chapa = Cena::de("Chapa", prontas::grade(20.0, 20.0, [4, 4]));
    let mut m = Mesa::nova("sessao-chapa", &chapa);
    let d = m.passa(json!({"op": "dar_espessura", "mm": 2, "para": "fora", "zona": "tudo"}));
    assert!((d.objetos[0].malha.medir().volume - 800.0).abs() < 0.01);

    let mut alto = prontas::circulo(5.0, 16);
    alto.posicoes.iter_mut().for_each(|p| p[2] = 8.0);
    let mut baixo = prontas::circulo(5.0, 16);
    baixo.triangulos.iter_mut().for_each(|t| t.swap(0, 1));
    let duas = Cena::de("Argolas", formas::juntar(&[baixo, alto]));
    let mut m = Mesa::nova("sessao-argolas", &duas);
    let d = m.passa(json!({"op": "ligar_bordas", "zona": "tudo"}));
    assert_eq!(abertos(&d.objetos[0].malha), 0);

    let mut m = Mesa::nova("sessao-furos", &Cena::de("Bola", formas::malha_furada()));
    let d = m.passa(json!({"op": "preencher", "zona": "tudo"}));
    assert_eq!(abertos(&d.objetos[0].malha), 0);
    m.recusa(json!({"op": "ligar_bordas", "zona": "tudo"}), "borda");
}

/// As deformações também limitam por uma região dita em números.
#[test]
fn deformar_so_uma_regiao() {
    let torre = Cena::de("Torre", formas::caixa(12.0, 12.0, 40.0));
    let torre = fazer(&torre, "subdividir", &json!({"vezes": 4})).unwrap();
    let mut c = torre.clone();
    let mut bola = motor::Objeto::novo("Bola", formas::esfera([0.0; 3], 12.0, 3));
    bola.posicao = [0.0, 0.0, 55.0];
    c.objetos.push(bola);
    let mut m = Mesa::nova("sessao-deformar", &c);
    let tons = image::GrayImage::from_pixel(4, 4, image::Luma([255]));
    tons.save(m.pasta.0.join("b.png")).unwrap();
    let ponta = json!({"tipo": "caixa", "min": [-20, -20, 25], "max": [20, 20, 50], "borda": 2});
    for op in [
        json!({"op": "deslocar_por_imagem", "imagem": m.pasta.em("b.png"), "mm": 0.5,
               "por": "x"}),
        json!({"op": "gaiola", "pontos": [2, 2, 2], "mover": [{"qual": [0, 0, 1], "mm": [1, 0, 1]}]}),
        json!({"op": "dobrar", "graus": 10, "eixo": "z", "para": "x"}),
        json!({"op": "projetar", "em": "Bola", "direcao": [0, 0, 1], "max_mm": 5}),
    ] {
        let mut op = op;
        op["objeto"] = json!("Torre");
        op["regiao"] = ponta.clone();
        let d = m.passa(op.clone());
        let par = torre.objetos[0].malha.posicoes.iter();
        let par = par.zip(&d.objetos[0].malha.posicoes);
        let (baixo, cima): (Vec<_>, Vec<_>) = par.partition(|x| x.0[2] < 24.9);
        assert!(baixo.iter().all(|(a, b)| a == b), "{op}");
        assert!(cima.iter().any(|(a, b)| a != b), "{op}");
        perto(caixa(&d, 1)[1], caixa(&c, 1)[1]);
    }
}
