//! Lê o pedido escrito, como `camisa + costas - gola`: separa as palavras, conhece os nomes e
//! monta a conta de `frase.rs`. Palavra que serve para duas coisas vira pergunta, e palavra
//! que não se conhece vira recusa: nada aqui é adivinhado.

use super::{
    cor,
    frase::{Ajuste, Filtro, No, Opcao, Para, Parada, Pergunta, mm},
    lado::Lado,
    terreno::Defeito,
};

/// Minúscula e sem acento, para "Braço" ser o mesmo que "braco".
pub fn limpo(t: &str) -> String {
    let troca = |c: char| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' => 'e',
        'í' | 'î' => 'i',
        'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    };
    t.trim().to_lowercase().chars().map(troca).collect()
}

/// Palavras que não mudam o pedido.
const SOLTAS: [&str; 29] = [
    "a", "o", "as", "os", "da", "do", "das", "dos", "de", "na", "no", "nas", "nos", "um", "uma",
    "so", "somente", "apenas", "toda", "todo", "todas", "todos", "lado", "parte", "partes", "area",
    "que", "mm", "altura",
];

/// Palavras que já querem dizer outra coisa, e por isso não servem de nome.
const DO_PEDIDO: [&str; 36] = [
    "e",
    "mais",
    "menos",
    "sem",
    "com",
    "tudo",
    "figura",
    "em",
    "ponto",
    "casca",
    "cascas",
    "cor",
    "acima",
    "abaixo",
    "entre",
    "parede",
    "espessura",
    "metade",
    "terco",
    "quarto",
    "frente",
    "costas",
    "cima",
    "baixo",
    "furo",
    "furos",
    "buracos",
    "cruzamentos",
    "ate",
    "crescer",
    "encolher",
    "alisar",
    "tapar",
    "tirar",
    "costura",
    "opcao",
];

/// A palavra do nome que não pode estar nele, se houver.
pub(crate) fn reservada(limpo: &str) -> Option<String> {
    let l: Vec<&str> = limpo.split(' ').collect();
    // "direita" serve dentro de um nome, como em "mão direita", mas não sozinha.
    let sozinha = |p: &str| {
        Para::da_palavra(&igual(p)).is_some() || cor::da_palavra(p).is_some() || SOLTAS.contains(&p)
    };
    if let [p] = l[..]
        && (sozinha(p) || p.parse::<f64>().is_ok())
    {
        return Some(p.into());
    }
    let dentro = l.iter().find(|p| DO_PEDIDO.contains(p));
    dentro.map(|p| (*p).to_owned())
}

/// Palavras diferentes que querem dizer a mesma coisa.
fn igual(p: &str) -> String {
    match p {
        "direito" | "direitos" | "direitas" => "direita",
        "esquerdo" | "esquerdos" | "esquerdas" => "esquerda",
        "tras" | "atras" | "traseira" | "costa" => "costas",
        "frontal" => "frente",
        "espessura" | "grossura" | "paredes" => "parede",
        "furo" | "buraco" | "buracos" => "furos",
        "lascas" => "cascas",
        "aumentar" | "expandir" | "cresca" => "crescer",
        "diminuir" | "encolha" => "encolher",
        "alise" => "alisar",
        "tape" => "tapar",
        "tire" => "tirar",
        p => p,
    }
    .into()
}

#[derive(Clone, Debug, PartialEq)]
enum Ficha {
    /// Já sem acento e com a forma comum dela.
    Palavra(String),
    Numero(f64),
    Ponto([f64; 3]),
    Cor([u8; 3]),
    Parte(u32),
    Sinal(char),
}

/// Uma ficha e o pedaço do texto de onde ela saiu.
type Marca = (Ficha, usize, usize);

/// Número no começo do texto, com o que sobra. `decimal` são os separadores aceitos.
fn numero(t: &str, sinal: bool, decimal: &[char]) -> Option<(f64, usize)> {
    let b = t.as_bytes();
    let mut i = usize::from(sinal && b.first() == Some(&b'-'));
    let inicio = i;
    let digitos = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    i = digitos(i);
    if i == inicio {
        return None;
    }
    if b.get(i).is_some_and(|c| decimal.contains(&char::from(*c))) {
        let fim = digitos(i + 1);
        if fim > i + 1 {
            i = fim;
        }
    }
    Some((t[..i].replace(',', ".").parse().ok()?, i))
}

/// Três números separados por vírgula, com ponto nos decimais: um lugar na figura.
fn tres(t: &str) -> Option<([f64; 3], usize)> {
    let mut p = [0.0; 3];
    let mut i = 0;
    for (k, c) in p.iter_mut().enumerate() {
        let (n, usou) = numero(&t[i..], true, &['.'])?;
        *c = n;
        i += usou;
        if k < 2 {
            i += t[i..]
                .strip_prefix(',')
                .map(|r| 1 + r.len() - r.trim_start().len())?;
        }
    }
    // Uma quarta conta é outra coisa.
    let resto = t[i..].trim_start();
    let mais = resto
        .strip_prefix(',')
        .is_some_and(|r| numero(r.trim_start(), true, &['.']).is_some());
    (!mais).then_some((p, i))
}

fn fichas(t: &str) -> Result<Vec<Marca>, String> {
    let mut l: Vec<Marca> = Vec::new();
    let mut i = 0;
    while let Some(c) = t[i..].chars().next() {
        let resto = &t[i..];
        let (ficha, usou) = if c.is_whitespace() {
            i += c.len_utf8();
            continue;
        } else if let Some((p, n)) = tres(resto) {
            (Ficha::Ponto(p), n)
        } else if let Some((x, n)) = numero(resto, false, &['.', ',']) {
            (Ficha::Numero(x), n)
        } else if c == '#' {
            let n = resto[1..]
                .bytes()
                .take_while(u8::is_ascii_alphanumeric)
                .count();
            let t = &resto[1..=n];
            let par = |k: usize| u8::from_str_radix(t.get(k..k + 2)?, 16).ok();
            match (n, par(0), par(2), par(4), t.parse()) {
                (6, Some(r), Some(g), Some(b), _) => (Ficha::Cor([r, g, b]), 7),
                (_, _, _, _, Ok(p)) => (Ficha::Parte(p), n + 1),
                _ => return Err(format!("#{t} não é parte (#12) nem cor (#A03020)")),
            }
        } else if c.is_alphabetic() || c == '_' {
            let mut n = 0;
            for (k, c) in resto.char_indices() {
                let ponto = c == '.' && resto[k + 1..].starts_with(char::is_alphanumeric);
                if !(c.is_alphanumeric() || c == '_' || ponto) {
                    break;
                }
                n = k + c.len_utf8();
            }
            (Ficha::Palavra(igual(&limpo(&resto[..n]))), n)
        } else if "+-&(),<>".contains(c) {
            (Ficha::Sinal(c), 1)
        } else if ".;:!?\"'".contains(c) {
            i += 1;
            continue;
        } else {
            return Err(format!("não entendi o sinal {c} no pedido"));
        };
        l.push((ficha, i, i + usou));
        i += usou;
    }
    Ok(l)
}

/// Os nomes que o pedido pode usar.
#[derive(Clone, Debug, Default)]
pub struct Vocabulario {
    /// Caminho inteiro e o lado da figura em que está.
    pub nomes: Vec<(String, Lado)>,
    pub pecas: Vec<String>,
    pub regioes: Vec<String>,
}

/// Palavras que contam num nome, por nível.
fn niveis(caminho: &str) -> Vec<Vec<String>> {
    let palavras = |n: &str| {
        let l = limpo(n);
        let l = l.split_whitespace().map(igual);
        l.filter(|p| !SOLTAS.contains(&p.as_str())).collect()
    };
    caminho.split('>').map(palavras).collect()
}

fn singular(p: &str) -> &str {
    p.strip_suffix('s').unwrap_or(p)
}

/// Quantas letras separam uma palavra da outra.
fn distancia(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut antes: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut agora = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            let troca = antes[j] + usize::from(x != *y);
            agora.push(troca.min(antes[j + 1] + 1).min(agora[j] + 1));
        }
        antes = agora;
    }
    antes[b.len()]
}

/// Um nome, o lado em que está e as palavras de cada nível dele.
type Conhecido<'a> = (&'a str, Lado, Vec<Vec<String>>);

enum Item {
    Area(No),
    Filtro(Filtro),
}

struct Leitor<'a> {
    texto: &'a str,
    l: Vec<Marca>,
    i: usize,
    v: &'a Vocabulario,
}

/// Tira do fim a escolha de uma opção: `camisa, opção 2` vira `camisa` e 2.
pub fn escolha(texto: &str) -> (&str, Option<usize>) {
    let l = fichas(texto).unwrap_or_default();
    if let [.., (Ficha::Palavra(p), i, _), (Ficha::Numero(n), ..)] = &l[..]
        && p == "opcao"
        && n.fract() == 0.0
    {
        let antes = texto[..*i].trim_end().trim_end_matches(',');
        return (antes, Some(*n as usize));
    }
    (texto, None)
}

/// Lê o pedido.
pub fn ler(texto: &str, v: &Vocabulario) -> Result<No, Parada> {
    let mut r = Leitor {
        texto,
        l: fichas(texto)?,
        i: 0,
        v,
    };
    if r.l.is_empty() {
        return Err("o pedido está vazio".into());
    }
    let n = r.frase()?;
    match r.l.get(r.i) {
        None => Ok(n),
        Some(m) => Err(format!("sobrou \"{}\" no pedido", &texto[m.1..]).into()),
    }
}

impl Leitor<'_> {
    fn palavra(&self, i: usize) -> Option<&str> {
        match self.l.get(i) {
            Some((Ficha::Palavra(p), ..)) => Some(p),
            _ => None,
        }
    }

    fn sinal(&self, c: char) -> bool {
        matches!(self.l.get(self.i), Some((Ficha::Sinal(s), ..)) if *s == c)
    }

    /// Passa pelas palavras que não mudam nada.
    fn pular(&mut self) {
        while self.palavra(self.i).is_some_and(|p| SOLTAS.contains(&p)) {
            // "parte 12" é o código dela.
            let parte = self.palavra(self.i).is_some_and(|p| p.starts_with("parte"));
            if parte && matches!(self.l.get(self.i + 1), Some((Ficha::Numero(_), ..))) {
                return;
            }
            self.i += 1;
        }
    }

    /// Passa pela palavra, se for ela.
    fn come(&mut self, l: &[&str]) -> bool {
        self.pular();
        let tem = self.palavra(self.i).is_some_and(|p| l.contains(&p));
        self.i += usize::from(tem);
        tem
    }

    fn um_numero(&mut self, para: &str) -> Result<f64, Parada> {
        self.pular();
        let Some((Ficha::Numero(n), ..)) = self.l.get(self.i) else {
            return Err(format!("{para}: falta dizer quantos mm").into());
        };
        let n = *n;
        self.i += 1;
        if self.palavra(self.i) == Some("mm") {
            self.i += 1;
        } else if let Some(u @ ("cm" | "m" | "polegadas")) = self.palavra(self.i) {
            return Err(format!("{para}: a medida é em mm, e não em {u}").into());
        }
        Ok(n)
    }

    /// `+`, `-` ou `&`, em sinal ou por extenso.
    fn operador(&mut self) -> Option<char> {
        let c = match self.l.get(self.i).map(|m| &m.0) {
            Some(Ficha::Sinal(c @ ('+' | '-' | '&'))) => *c,
            Some(Ficha::Palavra(p)) => match p.as_str() {
                "mais" | "e" | "com" => '+',
                "menos" | "sem" => '-',
                _ => return None,
            },
            _ => return None,
        };
        self.i += 1;
        Some(c)
    }

    fn frase(&mut self) -> Result<No, Parada> {
        let inicio = self.l.get(self.i).map_or(0, |m| m.1);
        let (area, filtros) = self.termo()?;
        // Só cor, parede e defeito: aí somar outra cor é somar mesmo.
        let mut so_materia = area.is_none() && !filtros.iter().any(Filtro::de_lugar);
        let mut eu = filtrar(area.unwrap_or(No::Tudo), filtros);
        loop {
            let fim = self.i;
            let Some(op) = self.operador() else {
                if self.sinal(',') {
                    self.i += 1;
                    eu = self.ajuste(eu)?;
                    so_materia = false;
                    continue;
                }
                return Ok(eu);
            };
            let comeco = self.i;
            let (area, filtros) = self.termo()?;
            let caixa = Box::new;
            eu = match (area, op) {
                (Some(a), op) => {
                    so_materia = false;
                    let b = caixa(filtrar(a, filtros));
                    match op {
                        '+' => No::Soma(caixa(eu), b),
                        '-' => No::Tira(caixa(eu), b),
                        _ => No::Cruza(caixa(eu), b),
                    }
                }
                (None, '-') => match <[Filtro; 1]>::try_from(filtros) {
                    Ok([f]) => No::TiraFiltro(caixa(eu), f),
                    Err(l) => {
                        let tira = filtrar(eu.clone(), l);
                        No::Tira(caixa(eu), caixa(tira))
                    }
                },
                (None, '+') if filtros.iter().all(|f| !f.de_lugar()) => {
                    if !so_materia {
                        let pedaco = |a: usize, b: usize| {
                            self.texto[self.l[a].1..self.l[b - 1].2].trim().to_owned()
                        };
                        let antes = self.texto[inicio..self.l[fim - 1].2].trim();
                        let outra = pedaco(comeco, self.i);
                        let depois = &self.texto[self.l[self.i - 1].2..];
                        let opcao = |pedido: String| Opcao {
                            pedido: format!("{}{pedido}{depois}", &self.texto[..inicio]),
                            nota: String::new(),
                        };
                        return Err(Parada::Pergunta(Pergunta {
                            texto: format!("\"{antes} + {outra}\" serve para duas áreas:"),
                            opcoes: vec![
                                opcao(format!("{antes} & {outra}")),
                                opcao(format!("{antes} + ({outra})")),
                            ],
                        }));
                    }
                    No::Soma(caixa(eu), caixa(filtrar(No::Tudo, filtros)))
                }
                // "camisa + costas" é a camisa, só nas costas.
                (None, _) => filtrar(eu, filtros),
            };
        }
    }

    /// Uma área e o que a limita, como `bermuda costas`.
    fn termo(&mut self) -> Result<(Option<No>, Vec<Filtro>), Parada> {
        let mut area = None;
        let mut filtros = Vec::new();
        loop {
            self.pular();
            let onde = self.l.get(self.i).map(|m| m.1);
            match self.item()? {
                Some(Item::Filtro(f)) => filtros.push(f),
                Some(Item::Area(a)) => {
                    if area.replace(a).is_some() {
                        let resto = &self.texto[onde.unwrap_or(0)..];
                        return Err(format!(
                            "antes de \"{resto}\" falta um sinal: + junta, - tira e & fica com o que é comum"
                        )
                        .into());
                    }
                }
                None if area.is_none() && filtros.is_empty() => {
                    return Err(match onde {
                        Some(i) => format!("não entendi \"{}\"", &self.texto[i..]),
                        None => "o pedido acaba no meio: falta uma área no fim".into(),
                    }
                    .into());
                }
                None => return Ok((area, filtros)),
            }
        }
    }

    /// O ponto que vem depois de `em`, `de` ou `no ponto`.
    fn um_ponto(&mut self) -> Option<[f64; 3]> {
        let antes = self.i;
        self.come(&["em"]);
        self.come(&["ponto"]);
        self.pular();
        if let Some((Ficha::Ponto(p), ..)) = self.l.get(self.i) {
            self.i += 1;
            return Some(*p);
        }
        self.i = antes;
        None
    }

    fn item(&mut self) -> Result<Option<Item>, Parada> {
        self.pular();
        let filtro = |f| Ok(Some(Item::Filtro(f)));
        let area = |n| Ok(Some(Item::Area(n)));
        if let Some(p) = self.um_ponto() {
            return area(No::Em(p));
        }
        let Some((ficha, ..)) = self.l.get(self.i).cloned() else {
            return Ok(None);
        };
        let p = match ficha {
            Ficha::Sinal('(') => {
                self.i += 1;
                let n = self.frase()?;
                if !self.sinal(')') {
                    return Err("falta fechar um parêntese".into());
                }
                self.i += 1;
                return area(n);
            }
            Ficha::Numero(n) if n.fract() == 0.0 => {
                self.i += 1;
                return area(No::Parte(n as u32));
            }
            Ficha::Parte(n) => {
                self.i += 1;
                return area(No::Parte(n));
            }
            Ficha::Cor(c) => {
                self.i += 1;
                return filtro(Filtro::CorExata(c));
            }
            Ficha::Palavra(p) => p,
            _ => return Ok(None),
        };
        // O nome que alguém deu vale mais do que a palavra solta.
        if let Some(n) = self.nome(false)? {
            return area(n);
        }
        let inicio = self.i;
        self.i += 1;
        match p.as_str() {
            "parte" | "partes" => return self.item(),
            "tudo" | "figura" => {
                self.come(&["inteira"]);
                return area(No::Tudo);
            }
            "direita" | "esquerda" => {
                let lado = if p == "direita" {
                    Lado::Direita
                } else {
                    Lado::Esquerda
                };
                self.come(&["figura"]);
                if self.come(&["imagem", "tela", "foto", "vista"]) {
                    return Err(self.lado_da_imagem(inicio, lado));
                }
                return filtro(Filtro::Lado(lado));
            }
            "frente" => return filtro(Filtro::Direcao(Para::Frente)),
            "costas" => return filtro(Filtro::Direcao(Para::Costas)),
            "cima" | "baixo" => {
                return Err(format!(
                    "\"{p}\" sozinho não basta: use \"metade de {p}\" ou \"virado para {p}\""
                )
                .into());
            }
            "virado" | "virada" | "olhando" => {
                self.come(&["para"]);
                self.pular();
                let para = self.palavra(self.i).and_then(Para::da_palavra);
                let para = para.ok_or("virado para onde? cima, baixo, frente ou costas")?;
                self.i += 1;
                return filtro(Filtro::Direcao(para));
            }
            "metade" | "terco" | "quarto" => {
                self.pular();
                let para = self.palavra(self.i).and_then(Para::da_palavra);
                let para = para.ok_or(format!("{p} de onde? de cima, de baixo, da direita..."))?;
                self.i += 1;
                self.come(&["figura"]);
                let n = ["metade", "terco", "quarto"].iter().position(|x| *x == p);
                return filtro(Filtro::Fatia(n.unwrap_or(0) as u32 + 2, para));
            }
            "acima" => return filtro(Filtro::Altura([self.um_numero("acima de")?, f64::INFINITY])),
            "abaixo" => {
                let n = self.um_numero("abaixo de")?;
                return filtro(Filtro::Altura([f64::NEG_INFINITY, n]));
            }
            "entre" => return filtro(Filtro::Altura(self.entre()?)),
            "parede" => return filtro(Filtro::Parede(self.parede()?)),
            "cor" => {
                if let Some(p) = self.um_ponto() {
                    return filtro(Filtro::CorEm(p));
                }
                self.pular();
                match self.item()? {
                    Some(i @ Item::Filtro(Filtro::Cor(_) | Filtro::CorExata(_))) => {
                        return Ok(Some(i));
                    }
                    _ => {
                        return Err(
                            "cor de onde? use \"vermelho\", \"#A03020\" ou \"cor em X, Y, Z\""
                                .into(),
                        );
                    }
                }
            }
            "furos" => return filtro(Filtro::Defeito(Defeito::Furos)),
            "cruzamentos" => return filtro(Filtro::Defeito(Defeito::Cruzamentos)),
            "arestas" if self.come(&["ruins"]) => {
                return filtro(Filtro::Defeito(Defeito::ArestasRuins));
            }
            "cascas" => {
                self.come(&["soltas"]);
                return filtro(Filtro::Defeito(Defeito::CascasSoltas));
            }
            "casca" => {
                let p = self
                    .um_ponto()
                    .ok_or("casca de onde? use \"casca em X, Y, Z\"")?;
                return area(No::Casca(p));
            }
            "ate" => return self.perto(),
            "menos" if self.palavra(self.i) == Some("de") => return self.perto(),
            _ => {}
        }
        self.i = inicio;
        if let Some(c) = cor::da_palavra(&p) {
            self.i += 1;
            return filtro(Filtro::Cor(c));
        }
        if DO_PEDIDO.contains(&p.as_str()) {
            return Ok(None);
        }
        self.nome(true).map(|n| n.map(Item::Area))
    }

    /// `até 8 mm da gola` ou `até 5 mm de X, Y, Z`.
    fn perto(&mut self) -> Result<Option<Item>, Parada> {
        let d = self.um_numero("até")?;
        if let Some(p) = self.um_ponto() {
            return Ok(Some(Item::Area(No::PertoDoPonto(d, p))));
        }
        match self.item()? {
            Some(Item::Area(n)) => Ok(Some(Item::Area(No::PertoDe(d, Box::new(n))))),
            _ => Err(format!("até {} mm de quê? falta a área ou o ponto", mm(d)).into()),
        }
    }

    fn entre(&mut self) -> Result<[f64; 2], Parada> {
        let a = self.um_numero("entre")?;
        self.come(&["e"]);
        let b = self.um_numero("entre")?;
        if a >= b {
            return Err(format!("entre {} e {} mm não sobra nada", mm(a), mm(b)).into());
        }
        Ok([a, b])
    }

    fn parede(&mut self) -> Result<[f64; 2], Parada> {
        if self.come(&["entre"]) {
            return self.entre();
        }
        let mut menor = None;
        loop {
            self.pular();
            let achou = match self.l.get(self.i).map(|m| &m.0) {
                Some(Ficha::Sinal('<')) => Some(true),
                Some(Ficha::Sinal('>')) => Some(false),
                Some(Ficha::Palavra(p)) => match p.as_str() {
                    "menor" | "abaixo" | "ate" | "menos" | "fina" | "fino" => Some(true),
                    "maior" | "acima" | "grossa" | "grosso" => Some(false),
                    "mais" => {
                        // "mais fina que" diz fina; só "mais de" diz acima.
                        self.i += 1;
                        menor = menor.or(Some(false));
                        continue;
                    }
                    _ => None,
                },
                _ => None,
            };
            let Some(a) = achou else { break };
            menor = Some(a);
            self.i += 1;
        }
        let menor = menor.ok_or("parede de quanto? use \"parede abaixo de 1,2 mm\"")?;
        let n = self.um_numero("parede")?;
        Ok(if menor { [0.0, n] } else { [n, f64::INFINITY] })
    }

    /// Na imagem de frente o lado aparece trocado: quem fala da imagem é perguntado.
    fn lado_da_imagem(&self, inicio: usize, lado: Lado) -> Parada {
        let (a, b) = (self.l[inicio].1, self.l[self.i - 1].2);
        let opcao = |l: Lado| Opcao {
            pedido: format!("{}{}{}", &self.texto[..a], l.nome(), &self.texto[b..]),
            nota: l.por_extenso(),
        };
        Parada::Pergunta(Pergunta {
            texto: "aqui o lado é sempre o da figura, e não o da imagem. Qual deles?".into(),
            opcoes: vec![opcao(lado.oposto()), opcao(lado)],
        })
    }

    /// Procura, a partir daqui, um nome dado, uma peça ou uma região. Sem `parecido`,
    /// só o que bate com todas as letras.
    fn nome(&mut self, parecido: bool) -> Result<Option<No>, Parada> {
        const PALAVRAS: usize = 8;
        // As palavras que podem ser do nome, e onde cada uma acaba.
        let mut l: Vec<(String, usize)> = Vec::new();
        for (k, m) in self.l.iter().enumerate().skip(self.i).take(PALAVRAS) {
            match &m.0 {
                Ficha::Palavra(p) if SOLTAS.contains(&p.as_str()) => {}
                Ficha::Palavra(p) if DO_PEDIDO.contains(&p.as_str()) => break,
                Ficha::Palavra(p) => l.push((p.clone(), k + 1)),
                Ficha::Numero(n) if n.fract() == 0.0 && !l.is_empty() => {
                    l.push((n.to_string(), k + 1));
                }
                Ficha::Sinal('>') if !l.is_empty() => {}
                _ => break,
            }
        }
        let ditas = |n: usize| -> Vec<&str> { l[..n].iter().map(|p| p.0.as_str()).collect() };
        let v = self.v;
        let nomes: Vec<Conhecido> = {
            let l = v.nomes.iter();
            l.map(|(n, lado)| (n.as_str(), *lado, niveis(n))).collect()
        };
        if let Some((no, n)) = self.peca_dita(&ditas(l.len()), &nomes) {
            self.i = l[n - 1].1;
            return Ok(Some(no));
        }
        for n in (1..=l.len()).rev() {
            let ditas = ditas(n);
            let bate = |niveis: &[Vec<String>]| niveis.iter().flatten().eq(&ditas);
            let inteiro = nomes.iter().find(|x| bate(&x.2));
            let achados: Vec<_> = match inteiro {
                Some(x) => vec![x],
                None => {
                    let fim = |x: &&Conhecido| {
                        let de_tras: Vec<_> = x.2.iter().rev().cloned().collect();
                        (0..x.2.len()).any(|k| bate(&x.2[k..]))
                            || (1..=de_tras.len()).any(|k| bate(&de_tras[..k]))
                    };
                    nomes.iter().filter(fim).collect()
                }
            };
            if achados.is_empty() {
                continue;
            }
            let fim = l[n - 1].1;
            return self.um_so(achados.iter().map(|x| (x.0, x.1)).collect(), fim);
        }
        for n in (1..=l.len()).rev() {
            let dita = ditas(n).join(" ");
            // "direito" já virou "direita" no pedido: o nome guardado passa pela mesma troca.
            let igual_ao_dito = |nome: &str| niveis(nome).iter().flatten().eq(&ditas(n));
            let peca = v.pecas.iter().find(|p| {
                let p = limpo(p);
                let curto = p.rsplit('.').next().unwrap_or_default();
                p == dita || curto == dita || igual_ao_dito(curto)
            });
            let regiao = || {
                let l = &v.regioes;
                l.iter().find(|r| limpo(r) == dita || igual_ao_dito(r))
            };
            let no = peca.map(|p| No::Peca(p.clone()));
            if let Some(no) = no.or_else(|| regiao().map(|r| No::Regiao(r.clone()))) {
                self.i = l[n - 1].1;
                return Ok(Some(no));
            }
        }
        if !parecido || l.is_empty() {
            return Ok(None);
        }
        // Só uma parte do nome, ou o plural dele.
        for n in (1..=l.len()).rev() {
            let ditas = ditas(n);
            let mut plural = true;
            let comeca = |x: &&Conhecido| {
                let ultimo = x.2.last().map_or(&[][..], |u| &u[..]);
                ultimo.len() >= n
                    && ultimo
                        .iter()
                        .zip(&ditas)
                        .all(|(a, b)| a == b || singular(a) == singular(b))
            };
            let achados: Vec<_> = nomes.iter().filter(comeca).collect();
            for x in &achados {
                let ultimo = x.2.last().into_iter().flatten();
                plural &= !ultimo.zip(&ditas).all(|(a, b)| a == b);
            }
            if achados.is_empty() {
                continue;
            }
            let fim = l[n - 1].1;
            if plural && ditas[0].ends_with('s') && achados.len() > 1 {
                self.i = fim;
                let mut soma = achados.iter().map(|x| No::Nome(x.0.into()));
                let primeira = soma.next().unwrap_or(No::Tudo);
                let juntar = |a, b| No::Soma(Box::new(a), Box::new(b));
                return Ok(Some(soma.fold(primeira, juntar)));
            }
            let achados: Vec<_> = achados.iter().map(|x| (x.0, x.1)).collect();
            return match &achados[..] {
                // Um nome só, mas não é o que foi dito: também se pergunta.
                [um] => Err(self.qual(&[*um], fim)),
                _ => self.um_so(achados, fim),
            };
        }
        let quanto = l
            .iter()
            .take_while(|p| !DO_PEDIDO.contains(&p.0.as_str()) && Para::da_palavra(&p.0).is_none());
        let fim = l[quanto.count().max(1) - 1].1;
        let dito = &self.texto[self.l[self.i].1..self.l[fim - 1].2];
        Err(self.nao_conheco(dito).into())
    }

    /// `peça zz` é a peça zz, e quantas palavras isso leva. O que se chama assim por inteiro
    /// vence.
    fn peca_dita(&self, ditas: &[&str], nomes: &[Conhecido]) -> Option<(No, usize)> {
        let ["peca", resto @ ..] = ditas else {
            return None;
        };
        let e_ela = |p: &str, dita: &str| {
            let p = limpo(p);
            p == dita || p.rsplit('.').next() == Some(dita)
        };
        let v = self.v;
        (1..=resto.len()).rev().find_map(|n| {
            let (dita, inteira) = (resto[..n].join(" "), ditas[..=n].join(" "));
            let peca = v.pecas.iter().find(|p| e_ela(p, &dita))?;
            let area = |x: &Conhecido| x.2.iter().any(|n| n.join(" ") == inteira);
            let outra = nomes.iter().any(area)
                || v.regioes.iter().any(|r| limpo(r) == inteira)
                || v.pecas.iter().any(|p| e_ela(p, &inteira));
            (!outra).then(|| (No::Peca(peca.clone()), n + 1))
        })
    }

    /// Entre vários nomes, o do lado que o pedido diz logo depois; senão, pergunta.
    fn um_so(&mut self, l: Vec<(&str, Lado)>, fim: usize) -> Result<Option<No>, Parada> {
        if let [(um, _)] = l[..] {
            self.i = fim;
            return Ok(Some(No::Nome(um.into())));
        }
        let quer = match self.palavra(fim) {
            Some("direita") => Some(Lado::Direita),
            Some("esquerda") => Some(Lado::Esquerda),
            _ => None,
        };
        let do_lado: Vec<_> = l.iter().filter(|x| Some(x.1) == quer).collect();
        if let [(um, _)] = do_lado[..] {
            self.i = fim + 1;
            return Ok(Some(No::Nome((*um).into())));
        }
        Err(self.qual(&l, fim))
    }

    fn qual(&self, l: &[(&str, Lado)], fim: usize) -> Parada {
        let (a, b) = (self.l[self.i].1, self.l[fim - 1].2);
        let dito = &self.texto[a..b];
        let opcoes = l.iter().map(|(n, _)| Opcao {
            pedido: format!("{}{n}{}", &self.texto[..a], &self.texto[b..]),
            nota: String::new(),
        });
        Parada::Pergunta(Pergunta {
            texto: match l.len() {
                1 => format!("não há \"{dito}\", só um nome parecido:"),
                n => format!("\"{dito}\" serve para {n} áreas:"),
            },
            opcoes: opcoes.collect(),
        })
    }

    fn nao_conheco(&self, dito: &str) -> String {
        let limpa = limpo(dito);
        let todos = self.v.nomes.iter().map(|n| n.0.as_str());
        let guardadas = self.v.pecas.iter().chain(&self.v.regioes);
        let todos = todos.chain(guardadas.map(String::as_str));
        let mut l: Vec<(usize, &str)> = todos
            .map(|n| {
                let ultimo = limpo(n.rsplit(['>', '.']).next().unwrap_or(n));
                (distancia(&ultimo, &limpa), n)
            })
            .collect();
        l.sort();
        let perto = l.first().filter(|x| x.0 <= 1 + limpa.len() / 5);
        if let Some((_, n)) = perto {
            return format!("não conheço \"{dito}\". Seria {n}?");
        }
        let nomes: Vec<&str> = l.iter().take(12).map(|x| x.1).collect();
        if nomes.is_empty() {
            return format!("não conheço \"{dito}\": nada tem nome nesta figura ainda");
        }
        format!("não conheço \"{dito}\". Existem: {}", nomes.join(", "))
    }

    /// O que vem depois da vírgula.
    fn ajuste(&mut self, eu: No) -> Result<No, Parada> {
        const BORDA: [&str; 3] = ["costura", "vinco", "borda"];
        let ajusta = |a| Ok(No::Ajusta(Box::new(eu.clone()), a));
        self.pular();
        if self.come(&["crescer"]) {
            let mm = self.um_numero("crescer")?;
            let ate_a_costura = self.come(&["ate"]) && self.come(&BORDA);
            return ajusta(Ajuste::Crescer { mm, ate_a_costura });
        }
        if self.come(&["encolher"]) {
            return ajusta(Ajuste::Encolher(self.um_numero("encolher")?));
        }
        if self.come(&["alisar"]) {
            self.come(&["borda"]);
            self.come(&["em"]);
            let tem = matches!(self.l.get(self.i), Some((Ficha::Numero(_), ..)));
            let mm = if tem { self.um_numero("alisar")? } else { 0.5 };
            return ajusta(Ajuste::Alisar(mm));
        }
        if self.come(&["tapar"]) {
            self.come(&["furos"]);
            return ajusta(Ajuste::Tapar);
        }
        if self.come(&["maior"]) {
            self.come(&["pedaco"]);
            return ajusta(Ajuste::MaiorPedaco);
        }
        let volta = self.i;
        if self.come(&["ate", "parar"]) && self.come(&BORDA) {
            return ajusta(Ajuste::Costura);
        }
        self.i = volta;
        if self.come(&["tirar"]) {
            if self.come(&["passa", "passar"]) && self.come(&BORDA) {
                return ajusta(Ajuste::Costura);
            }
            let (area, filtros) = self.termo()?;
            return Ok(match area {
                Some(a) => No::Tira(Box::new(eu), Box::new(filtrar(a, filtros))),
                None => {
                    let tira = filtrar(eu.clone(), filtros);
                    No::Tira(Box::new(eu), Box::new(tira))
                }
            });
        }
        // "camisa, sem a gola": o sinal depois da vírgula continua a conta.
        let i = self.i;
        if self.operador().is_some() {
            self.i = i;
            return Ok(eu);
        }
        match self.termo()? {
            (None, filtros) => Ok(filtrar(eu, filtros)),
            _ => Err(
                "depois da vírgula vem um ajuste, como \"crescer 1 mm\". Para juntar áreas use +"
                    .into(),
            ),
        }
    }
}

fn filtrar(area: No, filtros: Vec<Filtro>) -> No {
    let caber = |n, f| No::Filtra(Box::new(n), f);
    filtros.into_iter().fold(area, caber)
}
