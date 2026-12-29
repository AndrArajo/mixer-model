//! Passos 3.14 a 3.20: ficha, processo separado, os quatro tipos, permissão e o
//! exemplo em Python.

use crate::{
    comum::{Pasta, consta, recusou},
    versoes::{bola, ficha},
};
use motor::{
    Cena, arquivos,
    conferencia::{Origem, Trava},
    formas,
    plugin::{Autorizacao, Chamado, Plugin, Tipo, achar, cancelar, listar},
    regiao::{Forma, Regiao},
    sessao::Sessao,
    trabalho::{Fim, Trabalho},
    zona::Zona,
};
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// Um plug-in de mentira escrito em `sh`: `$1` é a pasta do pedido.
pub fn plugin(p: &Pasta, tipo: &str, script: &str, muda: Value) -> Plugin {
    escrever(p, "x", tipo, script, muda);
    Plugin::abrir(&p.0.join("plugins/x")).unwrap()
}

pub fn escrever(p: &Pasta, nome: &str, tipo: &str, script: &str, muda: Value) {
    let mut f = json!({
        "nome": nome, "versao": "1", "licenca": "MIT", "descricao": "teste", "tipo": tipo,
        "comando": ["sh", "rodar.sh"], "recebe": ["recorte"],
        "devolve": if tipo == "operacao" { json!(["forma"]) } else { json!([]) },
        "usa_gpu": false, "custa_dinheiro": false, "manda_para_fora": false, "tempo_limite_s": 20,
        "parametros": {"type": "object", "additionalProperties": false,
            "properties": {"n": {"type": "number", "maximum": 9}}},
        "exemplo": {"n": 1},
    });
    for (k, v) in muda.as_object().unwrap() {
        f[k] = v.clone();
    }
    p.com(&format!("plugins/{nome}/plugin.json"), f.to_string());
    p.com(
        &format!("plugins/{nome}/rodar.sh"),
        format!("cd \"$1\"\n{script}\n"),
    );
}

pub fn responde(json: &str) -> String {
    format!("echo '{json}' > resposta.json")
}

pub fn sessao(p: &Pasta) -> Sessao {
    Sessao::abrir(Trabalho::criar(&p.0.join("t"), ficha(), &bola()).unwrap()).unwrap()
}

fn topo() -> Zona {
    Zona::Forma(Forma::Esfera {
        centro: [0.0, 0.0, 20.0],
        raio: 6.0,
    })
}

pub fn chamar(plugin: &Plugin) -> Chamado<'_> {
    Chamado {
        plugin,
        zona: topo(),
        parametros: json!({}),
        autorizado: Autorizacao::default(),
        cargas: Default::default(),
    }
}

const NINGUEM: Autorizacao = Autorizacao {
    mandar_para_fora: false,
    gastar_dinheiro: false,
};

/// O exemplo de verdade, que vai junto com o projeto.
fn inflar() -> Option<Plugin> {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugins");
    achar(&raiz, "inflar").ok()
}

#[test]
fn a_ficha_precisa_dizer_tudo() {
    let p = Pasta::nova("ficha");
    let ver = |muda: Value| {
        escrever(&p, "x", "operacao", "", muda);
        Plugin::abrir(&p.0.join("plugins/x"))
    };
    assert_eq!(ver(json!({})).unwrap().ficha.mudanca_max_mm, 10.0);
    for (muda, diz) in [
        (json!({"nome": "y"}), "o nome precisa ser o da pasta"),
        (json!({"licenca": ""}), "falta versão ou licença"),
        (json!({"comando": []}), "falta o comando"),
        (
            json!({"tempo_limite_s": 0}),
            "tempo_limite_s vai de 1 a 3600",
        ),
        (json!({"mudanca_max_mm": 0}), "mudanca_max_mm vai até 1000"),
        (json!({"devolve": []}), "operação diz o que devolve"),
        (json!({"tipo": "medida"}), "os outros tipos deixam vazio"),
        (json!({"devolve": ["pecas"]}), "não cria nem apaga peças"),
        (json!({"le": ["xyz"]}), "le e grava são do tipo arquivo"),
        (json!({"usa_gpu": null}), "invalid type"),
        (json!({"extra": 1}), "unknown field"),
        (json!({"tipo": "dança"}), "unknown variant"),
    ] {
        recusou(ver(muda), diz);
    }
    // Quem esquece de dizer se manda dados para fora não entra.
    for campo in [
        "usa_gpu",
        "custa_dinheiro",
        "manda_para_fora",
        "licenca",
        "recebe",
    ] {
        let a = p.0.join("plugins/x/plugin.json");
        escrever(&p, "x", "operacao", "", json!({}));
        let mut f: Value = serde_json::from_slice(&std::fs::read(&a).unwrap()).unwrap();
        f.as_object_mut().unwrap().remove(campo);
        std::fs::write(&a, f.to_string()).unwrap();
        recusou(
            Plugin::abrir(&p.0.join("plugins/x")),
            &format!("missing field `{campo}`"),
        );
    }
}

#[test]
fn lista_em_ordem_e_sem_a_pasta_e_vazia() {
    let p = Pasta::nova("lista");
    let raiz = p.0.join("plugins");
    assert!(listar(&raiz).is_empty(), "sem a pasta não é erro");
    recusou(achar(&raiz, "x"), "não há plug-in em");
    escrever(&p, "b", "operacao", "", json!({}));
    escrever(&p, "a", "medida", "", json!({}));
    p.com("plugins/ruim/plugin.json", "{");
    p.com("plugins/LEIA.md", "x");
    let l = listar(&raiz);
    assert_eq!(
        l.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(),
        ["a", "b", "ruim"]
    );
    assert_eq!(l[0].1.as_ref().unwrap().ficha.tipo, Tipo::Medida);
    assert!(l[2].1.is_err());
    assert!(achar(&raiz, "b").is_ok());
    recusou(achar(&raiz, "c"), "não há o plug-in c. Existem: a, b, ruim");
    recusou(Plugin::abrir(&raiz.join("nada")), "plugin.json: ");
}

#[test]
fn permissao_negada_nem_comeca() {
    let p = Pasta::nova("permissao");
    let mut s = sessao(&p);
    let x = plugin(
        &p,
        "medida",
        &format!("touch rodei; {}", responde(r#"{"nota": 7}"#)),
        json!({"manda_para_fora": true, "custa_dinheiro": true}),
    );
    let mut c = chamar(&x);
    recusou(
        c.medir(&mut s),
        "x não rodou: manda o modelo para fora desta máquina",
    );
    recusou(
        c.medir(&mut s),
        "e custa dinheiro (--autorizar dinheiro). Só o dono",
    );
    c.autorizado.mandar_para_fora = true;
    recusou(c.medir(&mut s), "x não rodou: custa dinheiro");
    assert!(
        !p.0.join("t/pedidos").exists(),
        "nada foi escrito nem mandado"
    );
    c.autorizado.gastar_dinheiro = true;
    assert_eq!(c.medir(&mut s).unwrap().valor, 7.0);
}

#[test]
fn parametro_fora_do_limite_nem_comeca() {
    let p = Pasta::nova("parametro");
    let mut s = sessao(&p);
    let x = plugin(&p, "medida", &responde(r#"{"nota": 1}"#), json!({}));
    let mut c = chamar(&x);
    c.parametros = json!({"n": 10});
    recusou(c.medir(&mut s), "x: n = 10 está fora do limite: até 9");
    c.parametros = json!({"m": 1});
    recusou(c.medir(&mut s), "não conheço m");
    c.parametros = json!({"n": 1});
    recusou(
        c.propor(&mut s).map(|_| ()),
        "x é do tipo medida, não operacao",
    );
    assert!(c.medir(&mut s).is_ok());
}

#[test]
fn programa_que_falha_nao_derruba_o_motor() {
    let p = Pasta::nova("falha");
    let mut s = sessao(&p);
    for (script, diz) in [
        (
            "echo primeira; echo 'faltou memória' >&2; exit 3",
            "x: o programa falhou: faltou memória",
        ),
        ("exit 1", "sem dizer por quê"),
        ("true", "terminou sem deixar o resposta.json"),
        ("echo nada > resposta.json", "x: resposta.json: "),
        (
            r#"echo '{"erro": "área pequena"}' > resposta.json"#,
            "x: área pequena",
        ),
        (r#"echo '{"outro": 1}' > resposta.json"#, "unknown field"),
        ("kill -SEGV $$", "o programa falhou"),
        ("echo '{}' > resposta.json", "não trouxe malha"),
        (
            r#"echo '{"malha": "../../v00.mixer"}' > resposta.json"#,
            "não está na pasta do pedido",
        ),
        (
            r#"echo '{"malha": "nada.ply"}' > resposta.json"#,
            "nada.ply não está na pasta",
        ),
        (
            r#"echo '{"imagem": "recorte.ply"}' > resposta.json"#,
            "não tem textura para trocar",
        ),
    ] {
        let x = plugin(&p, "operacao", script, json!({}));
        recusou(chamar(&x).propor(&mut s).map(|_| ()), diz);
        assert_eq!(s.cena(), &bola());
    }
    let l: Vec<_> = s.trabalho.tentativas().collect();
    assert_eq!(l.len(), 11);
    assert!(
        l.iter()
            .all(|t| t.resultado == Fim::Erro && t.plugin.is_some())
    );
    let x = plugin(&p, "operacao", "", json!({"comando": ["nao_existe_isto"]}));
    recusou(
        chamar(&x).propor(&mut s).map(|_| ()),
        "não consegui rodar nao_existe_isto",
    );
}

#[test]
fn programa_travado_e_encerrado_com_os_filhos() {
    let p = Pasta::nova("travado");
    let mut s = sessao(&p);
    // Deixa um filho rodando, que também precisa morrer.
    let script = "(sleep 2.5; touch filho_vivo) & sleep 60";
    let x = plugin(&p, "medida", script, json!({"tempo_limite_s": 1}));
    let t = Instant::now();
    recusou(chamar(&x).medir(&mut s), "x: passou de 1 s e foi encerrado");
    assert!(t.elapsed() < Duration::from_secs(5));
    std::thread::sleep(Duration::from_millis(2000));
    assert!(
        !p.0.join("t/pedidos/001_x/filho_vivo").exists(),
        "sobrou filho rodando"
    );
    assert!(!p.0.join("t/pedidos/001_x/rodando").exists());
}

#[test]
fn texto_sem_fim_e_encerrado() {
    let p = Pasta::nova("tagarela");
    let mut s = sessao(&p);
    let x = plugin(&p, "medida", "yes", json!({}));
    recusou(chamar(&x).medir(&mut s), "escreveu texto demais");
}

#[test]
fn botao_de_cancelar() {
    let p = Pasta::nova("cancelar");
    let mut s = sessao(&p);
    let pasta = p.0.join("t");
    assert_eq!(cancelar(&pasta), Ok(0));
    let x = plugin(&p, "medida", "sleep 60", json!({"tempo_limite_s": 50}));
    let quem = std::thread::spawn({
        let pasta = pasta.clone();
        move || {
            for _ in 0..500 {
                if cancelar(&pasta) == Ok(1) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            false
        }
    });
    let t = Instant::now();
    recusou(chamar(&x).medir(&mut s), "x: cancelado");
    assert!(quem.join().unwrap() && t.elapsed() < Duration::from_secs(20));
    assert_eq!(cancelar(&pasta), Ok(0));
}

#[test]
fn nenhuma_senha_da_maquina_vai_junto() {
    let p = Pasta::nova("ambiente");
    let mut s = sessao(&p);
    // O cargo põe dezenas de variáveis no teste; nenhuma pode passar.
    let script = format!("env > ambiente; {}", responde(r#"{"nota": 1}"#));
    let x = plugin(&p, "medida", &script, json!({}));
    chamar(&x).medir(&mut s).unwrap();
    let t = std::fs::read_to_string(p.0.join("t/pedidos/001_x/ambiente")).unwrap();
    let mut nomes: Vec<&str> = t
        .lines()
        .filter_map(|l| Some(l.split_once('=')?.0))
        .collect();
    nomes.retain(|n| !["PWD", "OLDPWD", "SHLVL", "_"].contains(n));
    nomes.sort_unstable();
    assert_eq!(nomes, ["HOME", "LANG", "PATH", "PYTHONDONTWRITEBYTECODE"]);
}

#[test]
fn tipo_medida_da_nota() {
    let p = Pasta::nova("nota");
    let mut s = sessao(&p);
    let boa = responde(r#"{"nota": 8.5, "unidade": "de 10", "texto": "liso"}"#);
    let x = plugin(&p, "medida", &boa, json!({}));
    let n = chamar(&x).medir(&mut s).unwrap();
    assert_eq!(
        (n.valor, n.unidade.as_str(), n.texto.as_str()),
        (8.5, "de 10", "liso")
    );
    let resumo = s.trabalho.historico.last().unwrap().evento.resumo();
    assert_eq!(resumo, "v00 teve nota 8.5 de 10");
    let x = plugin(&p, "medida", &responde(r#"{"texto": "x"}"#), json!({}));
    recusou(chamar(&x).medir(&mut s), "não trouxe a nota");
    assert_eq!(s.cena(), &bola());
}

#[test]
fn tipo_alvo_nao_muda_a_figura() {
    let p = Pasta::nova("alvo");
    let mut s = sessao(&p);
    let script = format!(
        "cp recorte.ply alvo.ply; {}",
        responde(r#"{"alvo": "alvo.ply"}"#)
    );
    let x = plugin(&p, "alvo", &script, json!({}));
    let a = chamar(&x).mirar(&mut s).unwrap();
    assert!(a.maior_distancia_mm < 1e-3 && a.versao == "v00");
    assert!(p.0.join("t").join(&a.arquivo).exists());
    assert_eq!((s.cena(), s.passos().len()), (&bola(), 0));
    let resumo = s.trabalho.historico.last().unwrap().evento.resumo();
    assert!(resumo.starts_with("alvo novo: alvos/001_x"), "{resumo}");
    // Alvo longe demais da figura.
    let longe = Cena::de("L", formas::esfera([40.0, 0.0, 0.0], 3.0, 2));
    arquivos::gravar(&longe, &p.0.join("longe.ply")).unwrap();
    let script = format!(
        "cp {} alvo.ply; {}",
        p.em("longe.ply"),
        responde(r#"{"alvo": "alvo.ply"}"#)
    );
    let x = plugin(&p, "alvo", &script, json!({}));
    recusou(chamar(&x).mirar(&mut s), "da figura, e o limite é 10 mm");
}

#[test]
fn tipo_arquivo_le_e_grava() {
    let p = Pasta::nova("formato");
    // O formato `xyz` deste teste é um PLY com outro nome.
    let script = "if grep -q '\"ler\"' pedido.json; then cp entrada.xyz a.ply; echo '{\"arquivo\": \"a.ply\"}' > resposta.json
        else cp cena.ply saida.xyz; echo '{\"arquivo\": \"saida.xyz\"}' > resposta.json; fi";
    let formatos = json!({"le": ["xyz"], "grava": ["xyz"], "recebe": []});
    let x = plugin(&p, "arquivo", script, formatos);
    let saida = p.0.join("bola.xyz");
    x.gravar(&bola(), &saida, &p.0.join("a"), NINGUEM).unwrap();
    let volta = x.ler(&saida, &p.0.join("b"), NINGUEM).unwrap();
    assert_eq!(
        volta.objetos[0].malha.posicoes,
        bola().objetos[0].malha.posicoes
    );
    recusou(
        x.gravar(&bola(), &saida, &p.0.join("c"), NINGUEM),
        "já existe",
    );
    recusou(
        x.gravar(&bola(), &p.0.join("a.abc"), &p.0.join("c"), NINGUEM),
        "x não grava .abc, só: xyz",
    );
    recusou(
        x.ler(&p.0.join("a.abc"), &p.0.join("c"), NINGUEM),
        "x não lê .abc",
    );
    assert_eq!(
        x.testar(&p.0.join("d"), NINGUEM).unwrap(),
        "gravou e leu a bola: 20480 triângulos"
    );
    // Um que perde triângulos é pego pelo teste.
    let outra = Cena::de("O", formas::cubo(2.0));
    arquivos::gravar(&outra, &p.0.join("o.ply")).unwrap();
    let ruim = script.replace("cp entrada.xyz", &format!("cp {}", p.em("o.ply")));
    let x = plugin(
        &p,
        "arquivo",
        &ruim,
        json!({"le": ["xyz"], "grava": ["xyz"], "recebe": []}),
    );
    recusou(x.testar(&p.0.join("e"), NINGUEM), "e voltou com 12");
    let x = plugin(&p, "arquivo", script, json!({"le": ["xyz"], "recebe": []}));
    recusou(
        x.testar(&p.0.join("f"), NINGUEM),
        "ler e gravar o mesmo formato",
    );
}

#[test]
fn testar_roda_cada_tipo_numa_bola() {
    let p = Pasta::nova("testar");
    let x = plugin(
        &p,
        "medida",
        &responde(r#"{"nota": 3, "unidade": "mm"}"#),
        json!({}),
    );
    assert_eq!(x.testar(&p.0.join("a"), NINGUEM).unwrap(), "deu nota 3 mm");
    let script = format!("cp recorte.ply a.ply; {}", responde(r#"{"alvo": "a.ply"}"#));
    let x = plugin(&p, "alvo", &script, json!({}));
    assert_eq!(
        x.testar(&p.0.join("b"), NINGUEM).unwrap(),
        "mirou a até 0.00 mm"
    );
    // Devolve o recorte igual: a conferência nota que nada mudou.
    let script = format!(
        "cp recorte.ply a.ply; {}",
        responde(r#"{"malha": "a.ply"}"#)
    );
    let x = plugin(&p, "operacao", &script, json!({}));
    recusou(
        x.testar(&p.0.join("c"), NINGUEM),
        "a conferência recusou: x: não mudou nada",
    );
}

#[test]
fn troca_de_textura_passa_pela_conferencia_de_cor() {
    let p = Pasta::nova("cor");
    let mut c = bola();
    let m = &mut c.objetos[0].malha;
    m.uv = vec![[[0.1, 0.1], [0.9, 0.1], [0.5, 0.9]]; m.triangulos.len()];
    let png = |cor: [u8; 3], nome: &str| {
        let a = p.0.join(nome);
        motor::tela::Tela::nova(4, 4, cor).gravar(&a).unwrap();
        std::fs::read(a).unwrap()
    };
    c.imagens.push(motor::Imagem {
        nome: "cor".into(),
        dados: png([9; 3], "a.png"),
    });
    let tinta = motor::Material {
        nome: "m".into(),
        cor: [1.0; 4],
        imagem: Some(0),
    };
    c.materiais.push(tinta);
    let nova = png([200, 0, 0], "b.png");
    let mut s = Sessao::abrir(Trabalho::criar(&p.0.join("t"), ficha(), &c).unwrap()).unwrap();
    let script = format!(
        "cp {} nova.png; {}",
        p.em("b.png"),
        responde(r#"{"imagem": "nova.png"}"#)
    );
    // Todas as faces usam a mesma imagem: a cor muda fora da área.
    let x = plugin(
        &p,
        "operacao",
        &script,
        json!({"devolve": ["cor"], "recebe": ["textura"]}),
    );
    let r = chamar(&x).propor(&mut s).unwrap();
    consta(&r.motivos, "a cor mudou fora da zona");
    let mut tudo = chamar(&x);
    tudo.zona = Zona::Tudo;
    let r = tudo.propor(&mut s).unwrap();
    assert!(r.motivos.is_empty(), "{:?}", r.motivos);
    assert_eq!(s.cena().imagens[0].dados, nova);
    let x = plugin(&p, "operacao", &script, json!({"devolve": ["forma"]}));
    let mut tudo = chamar(&x);
    tudo.zona = Zona::Tudo;
    // Trocar a mesma imagem de novo não muda nada, então volta.
    consta(&tudo.propor(&mut s).unwrap().motivos, "não mudou nada");
}

#[test]
fn o_exemplo_em_python_propoe_e_o_motor_confere() {
    let Some(x) = inflar() else {
        return; // Sem a pasta de plug-ins, o resto do motor segue igual.
    };
    let p = Pasta::nova("inflar");
    let r = x.testar(&p.0.join("teste"), NINGUEM).unwrap();
    assert!(r.contains("propôs uma mudança de até 0.40 mm"), "{r}");
    let mut s = sessao(&p);
    let mut c = chamar(&x);
    c.parametros = json!({"mm": 0.5});
    let r = c.propor(&mut s).unwrap();
    assert!(r.motivos.is_empty(), "{:?}", r.motivos);
    let m = &r.medidas[0].1.mudanca;
    assert!((m.maior_mm - 0.5).abs() < 0.01 && m.onde[2] > 18.0);
    s.gravar(None).unwrap();
    // O resultado fica na versão: ela abre mesmo sem o plug-in.
    let t = Trabalho::olhar(&s.trabalho.pasta).unwrap();
    assert_eq!(&t.cena("v01").unwrap(), s.cena());
    let t = t.tentativas().last().unwrap().plugin.clone().unwrap();
    assert_eq!(
        (t["nome"].as_str(), t["licenca"].as_str()),
        (Some("inflar"), Some("MIT"))
    );

    // O plug-in não passa por cima da trava.
    let trava = Trava {
        area: Regiao::nova(Forma::Esfera {
            centro: [0.0, 0.0, 20.5],
            raio: 2.0,
        }),
        por: Origem::Mao,
        motivo: "minha".into(),
        versao: "v01".into(),
        em: String::new(),
    };
    s.trabalho.travar("topo", trava).unwrap();
    let antes = s.cena().clone();
    consta(&c.propor(&mut s).unwrap().motivos, "área travada topo");
    assert_eq!(s.cena(), &antes);
    // Nem do limite da ficha.
    c.parametros = json!({"mm": 3});
    recusou(
        c.propor(&mut s).map(|_| ()),
        "mm = 3 está fora do limite: de -2 até 2",
    );
}
