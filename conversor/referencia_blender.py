"""Roda no Blender, em formas simples, o mesmo que o motor faz, e escreve o resultado.

O motor é comparado com isto em testes/motor/operacoes/blender.rs. Só usa a API pública do Blender;
nada do código dele é copiado. Uso: ./dev referencia
"""

import json
import math
import os

import bpy  # antes do bmesh: é ele que o traz
import bmesh
from mathutils import Matrix, Vector

EXATA = 0.001
APROXIMADA = 0.05
CASOS = {}


def caso(f):
    """Registra uma função que devolve os casos dela."""
    CASOS[f.__name__] = f
    return f


# ---------------------------------------------------------------- malhas

def arredondar(p):
    return [round(c, 5) + 0.0 for c in p]


def nova(faz, *, sobe=0.0):
    """BMesh feita por `faz`, com a base onde o motor a põe."""
    bm = bmesh.new()
    faz(bm)
    bmesh.ops.translate(bm, verts=bm.verts[:], vec=(0, 0, sobe))
    bm.normal_update()
    for lista in (bm.verts, bm.edges, bm.faces):
        lista.ensure_lookup_table()
    return bm


def cubo(lado=10.0, dx=0.0):
    bm = nova(lambda b: bmesh.ops.create_cube(b, size=lado), sobe=lado / 2)
    bmesh.ops.translate(bm, verts=bm.verts[:], vec=(dx, 0, 0))
    return bm


def chapa(n=4, lado=10.0):
    return nova(lambda b: bmesh.ops.create_grid(b, x_segments=n, y_segments=n, size=lado / 2))


def bola(raio=5.0, divisoes=3):
    return nova(lambda b: bmesh.ops.create_icosphere(b, subdivisions=divisoes, radius=raio),
                sobe=raio)


def torre(cortes=8, lado=4.0, altura=16.0):
    """Coluna quadrada cortada em andares: o que se curva e se torce."""
    bm = cubo(lado)
    bmesh.ops.scale(bm, verts=bm.verts[:], vec=(1, 1, altura / lado))
    deitadas = [e for e in bm.edges if abs(e.verts[0].co.z - e.verts[1].co.z) > 1]
    bmesh.ops.subdivide_edges(bm, edges=deitadas, cuts=cortes, use_grid_fill=True)
    bm.normal_update()
    return bm


def triangular(bm):
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.normal_update()
    return bm


def em_malha(bm):
    me = bpy.data.meshes.new("m")
    bm.to_mesh(me)
    return me


def objeto(bm, nome="Peca"):
    for ob in [o for o in bpy.data.objects if o.name == nome]:
        bpy.data.objects.remove(ob)
    ob = bpy.data.objects.new(nome, em_malha(bm))
    bpy.context.scene.collection.objects.link(ob)
    bpy.context.view_layer.update()
    return ob


def tabela(me, nome="Peca", matriz=None):
    """Pontos e triângulos, como o motor lê."""
    me.calc_loop_triangles()
    m = matriz or Matrix()
    d = {"nome": nome, "p": [arredondar(m @ v.co) for v in me.vertices],
         "t": [list(t.vertices) for t in me.loop_triangles]}
    if me.uv_layers:
        uv = me.uv_layers[0].data
        d["uv"] = [[[round(c, 6) for c in uv[i].uv] for i in t.loops] for t in me.loop_triangles]
    return d


def medida(me, nome="Peca", matriz=None):
    """O que o motor precisa acertar: os pontos, a área e o volume."""
    m = matriz or Matrix()
    me.calc_loop_triangles()
    p = [m @ v.co for v in me.vertices]
    area = volume = 0.0
    for t in me.loop_triangles:
        a, b, c = (p[i] for i in t.vertices)
        area += (b - a).cross(c - a).length / 2
        volume += a.dot(b.cross(c)) / 6
    return {"nome": nome, "p": sorted(arredondar(q) for q in p),
            "area": round(area, 4), "volume": round(volume, 4)}


def feito(ob, nome=None):
    """A peça com os modificadores feitos e no lugar dela."""
    bpy.context.view_layer.update()
    g = bpy.context.evaluated_depsgraph_get()
    e = ob.evaluated_get(g)
    r = medida(e.to_mesh(), nome or ob.name, ob.matrix_world)
    e.to_mesh_clear()
    return r


def linha(op, parametros, antes, depois, **mais):
    d = {"op": op, "parametros": parametros, "antes": antes, "depois": depois,
         "tolerancia": EXATA}
    d.update(mais)
    return d


def faces_escolhidas(me, serve):
    """Os triângulos das faces do Blender em que `serve` é verdade."""
    me.calc_loop_triangles()
    return {"modo": "face", "pontos": [
        [arredondar(me.vertices[i].co) for i in t.vertices]
        for t in me.loop_triangles if serve(me.polygons[t.polygon_index])]}


def arestas_escolhidas(edges):
    return {"modo": "aresta",
            "pontos": [[arredondar(v.co) for v in e.verts] for e in edges]}


def na_malha(op, parametros, bm, faz, escolha=None, **mais):
    """Um caso de uma operação do bmesh sobre uma peça só."""
    me = em_malha(bm)
    antes = [tabela(me)]
    e = escolha(me) if callable(escolha) else escolha
    faz(bm)
    bm.normal_update()
    if e:
        mais["escolha"] = e
    return linha(op, parametros, antes, [medida(em_malha(bm))], **mais)


def no_topo(z):
    return lambda f: f.normal.z > 0.9 and abs(f.center.z - z) < 1e-4


# ---------------------------------------------------------------- 5.6 formas prontas

@caso
def criar():
    def um(forma, faz, sobe=0.0, **mais):
        bm = nova(faz, sobe=sobe)
        return linha("criar", {"forma": forma, "nome": "Peca"}, [], [medida(em_malha(bm))], **mais)

    ops = bmesh.ops

    def anel(bm):
        bpy.ops.mesh.primitive_torus_add(major_radius=8, minor_radius=2, major_segments=24,
                                         minor_segments=8)
        ob = bpy.context.object
        bm.from_mesh(ob.data)
        bpy.data.objects.remove(ob)

    def tubo(bm):
        c = bpy.data.curves.new("c", "CURVE")
        c.dimensions, c.bevel_depth, c.bevel_resolution, c.use_fill_caps = "3D", 1.0, 4, True
        s = c.splines.new("POLY")
        s.points.add(1)
        for p, co in zip(s.points, [(0, 0, 0), (0, 0, 10)]):
            p.co = (*co, 1)
        ob = bpy.data.objects.new("c", c)
        bpy.context.scene.collection.objects.link(ob)
        bpy.context.view_layer.update()
        e = ob.evaluated_get(bpy.context.evaluated_depsgraph_get())
        bm.from_mesh(e.to_mesh())
        bpy.data.objects.remove(ob)
        ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-5)

    return [
        um({"tipo": "plano", "lado": 10}, lambda b: ops.create_grid(
            b, x_segments=1, y_segments=1, size=5)),
        um({"tipo": "grade", "lados": [12, 12], "divisoes": [3, 4]}, lambda b: ops.create_grid(
            b, x_segments=3, y_segments=4, size=6)),
        um({"tipo": "cubo", "lados": [10, 10, 10]}, lambda b: ops.create_cube(b, size=10), 5),
        um({"tipo": "circulo", "raio": 6, "lados": 20}, lambda b: ops.create_circle(
            b, cap_ends=True, cap_tris=True, segments=20, radius=6)),
        um({"tipo": "esfera", "raio": 5, "lados": 16, "aneis": 8},
           lambda b: ops.create_uvsphere(b, u_segments=16, v_segments=8, radius=5), 5),
        um({"tipo": "icosfera", "raio": 5, "divisoes": 3},
           lambda b: ops.create_icosphere(b, subdivisions=3, radius=5), 5),
        um({"tipo": "cilindro", "raio": 4, "altura": 10, "lados": 24}, lambda b: ops.create_cone(
            b, cap_ends=True, segments=24, radius1=4, radius2=4, depth=10), 5),
        um({"tipo": "cone", "raio": 4, "raio_topo": 0, "altura": 10, "lados": 24},
           lambda b: ops.create_cone(b, cap_ends=True, segments=24, radius1=4, radius2=0,
                                     depth=10), 5, solda=True),
        um({"tipo": "cone", "raio": 4, "raio_topo": 2, "altura": 10, "lados": 24},
           lambda b: ops.create_cone(b, cap_ends=True, segments=24, radius1=4, radius2=2,
                                     depth=10), 5),
        um({"tipo": "anel", "raio": 8, "tubo": 2, "lados": 24, "lados_do_tubo": 8}, anel, 2),
        um({"tipo": "tubo", "pontos": [[0, 0, 0], [0, 0, 10]], "raio": 1, "lados": 12}, tubo),
    ]


# ---------------------------------------------------------------- 5.3 e 5.4 mover

@caso
def mover():
    def todos(b):
        return b.verts[:]

    def matriz(b, m):
        bmesh.ops.transform(b, matrix=m, verts=todos(b))

    def em_volta(c, m):
        return Matrix.Translation(c) @ m @ Matrix.Translation(-Vector(c))

    meio = Vector((0, 0, 5))
    giro = (Matrix.Rotation(math.radians(10), 4, "Z") @ Matrix.Rotation(math.radians(20), 4, "Y")
            @ Matrix.Rotation(math.radians(30), 4, "X"))
    l = [
        na_malha("girar", {"graus": 37, "eixo": "z"}, cubo(),
                 lambda b: matriz(b, em_volta(meio, Matrix.Rotation(math.radians(37), 4, "Z")))),
        na_malha("girar", {"graus": 25, "eixo": [1, 1, 0], "centro": "base"}, cubo(),
                 lambda b: matriz(b, Matrix.Rotation(math.radians(25), 4, Vector((1, 1, 0))))),
        na_malha("puxar", {"vetor": [1, -2, 3]}, cubo(),
                 lambda b: bmesh.ops.translate(b, verts=todos(b), vec=(1, -2, 3))),
        na_malha("escalar", {"fator": [1.5, 1, 0.5], "centro": [0, 0, 0]}, cubo(),
                 lambda b: bmesh.ops.scale(b, verts=todos(b), vec=(1.5, 1, 0.5))),
        na_malha("transformar", {"rotacao_graus": [30, 20, 10], "escala": [1.2, 1, 0.8],
                                 "mover": [1, 2, 3], "apoiar_chao": False}, cubo(),
                 lambda b: matriz(b, Matrix.Translation((1, 2, 3)) @ em_volta(
                     meio, giro @ Matrix.Diagonal((1.2, 1, 0.8, 1))))),
    ]

    def espelhar(b):
        matriz(b, Matrix.Diagonal((-1, 1, 1, 1)))
        bmesh.ops.reverse_faces(b, faces=b.faces[:])

    torto = cubo()
    torto.verts[0].co += Vector((-2, -1, 0))
    l.append(na_malha("espelhar", {"eixo": "x", "centro": "origem"}, torto, espelhar))

    # Inflar é andar pela normal do vértice, como o deslocamento sem imagem.
    ob = objeto(bola())
    antes = [tabela(ob.data)]
    m = ob.modifiers.new("d", "DISPLACE")
    m.strength, m.mid_level, m.direction = 0.5, 0.0, "NORMAL"
    l.append(linha("inflar", {"mm": 0.5}, antes, [feito(ob)]))

    # A edição proporcional do Blender é a área em bola sem miolo.
    ob = objeto(triangular(chapa(10)))
    antes = [tabela(ob.data)]
    do_meio = min(ob.data.vertices, key=lambda v: v.co.length).index
    editar(ob, "VERT")
    ob.data.vertices[do_meio].select = True
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.transform.translate(value=(0, 0, 2), use_proportional_edit=True,
                                proportional_edit_falloff="SMOOTH", proportional_size=4)
    bpy.ops.object.mode_set(mode="OBJECT")
    area = {"tipo": "esfera", "centro": [0, 0, 0], "raio": 4, "nucleo": 0}
    l.append(linha("puxar", {"vetor": [0, 0, 2], "regiao": area}, antes, [feito(ob)]))
    return l


def editar(ob, modo):
    """Deixa a peça ativa, sem nada escolhido, no modo pedido, fora da edição."""
    bpy.context.view_layer.update()
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.context.tool_settings.mesh_select_mode = [modo == m for m in ("VERT", "EDGE", "FACE")]
    bpy.ops.mesh.select_all(action="DESELECT")
    bpy.ops.object.mode_set(mode="OBJECT")


# ---------------------------------------------------------------- 5.7 criar volume

@caso
def volume():
    ops = bmesh.ops

    def de_cima(b, z=10):
        return [f for f in b.faces if no_topo(z)(FaceBM(f))]

    def extrudar(b, faces, passo):
        r = ops.extrude_face_region(b, geom=faces)
        ops.delete(b, geom=faces, context="FACES")
        b.normal_update()
        novos = [v for v in r["geom"] if isinstance(v, bmesh.types.BMVert)]
        passo(novos)

    def junto(b):
        extrudar(b, de_cima(b), lambda vs: ops.translate(b, verts=vs, vec=(0, 0, 3)))

    def cada(b):
        r = ops.extrude_discrete_faces(b, faces=b.faces[:])
        b.normal_update()
        for f in r["faces"]:
            ops.translate(b, verts=f.verts[:], vec=f.normal * 2)

    def pela_normal(b):
        """Uma calota da bola, cada ponto para onde ele olha na calota."""
        faces = [f for f in b.faces if f.calc_center_median().z > 7]

        def passo(vs):
            novas = [f for f in b.faces if all(v in set(vs) for v in f.verts)]
            soma = {v: Vector() for v in vs}
            for f in novas:
                for c in f.loops:
                    soma[c.vert] += f.normal * c.calc_angle()
            for v, n in soma.items():
                v.co += n.normalized()

        extrudar(b, faces, passo)

    def inserir(b, cada_face=False):
        if cada_face:
            ops.inset_individual(b, faces=b.faces[:], thickness=1.5, depth=0.5,
                                 use_even_offset=True)
        else:
            ops.inset_region(b, faces=de_cima(b), thickness=2, depth=-1, use_even_offset=True)

    def bisel(b, arestas):
        ops.bevel(b, geom=arestas, offset=1, offset_type="OFFSET", segments=1, profile=0.5,
                  affect="EDGES")

    l = [
        na_malha("extrudar", {"mm": 3}, cubo(), junto, lambda me: faces_escolhidas(me, no_topo(10))),
        na_malha("extrudar", {"mm": 2, "modo": "cada_face"}, cubo(), cada, solda=False),
        na_malha("extrudar", {"mm": 1, "modo": "normal"}, bola(), pela_normal,
                 lambda me: faces_escolhidas(me, lambda f: f.center.z > 7), so_pontos=True),
        na_malha("inserir_face", {"mm": 2, "altura_mm": -1}, cubo(), inserir,
                 lambda me: faces_escolhidas(me, no_topo(10))),
        na_malha("inserir_face", {"mm": 1.5, "altura_mm": 0.5, "cada_face": True}, cubo(),
                 lambda b: inserir(b, True)),
        na_malha("chanfrar", {"mm": 1}, cubo(), lambda b: bisel(b, b.edges[:])),
    ]
    b = cubo()
    alto = [e for e in b.edges if all(v.co.z > 9 for v in e.verts)]
    l.append(na_malha("chanfrar", {"mm": 1}, b, lambda b: bisel(b, alto), arestas_escolhidas(alto)))
    b = cubo()
    uma = [e for e in b.edges if all(v.co.z > 9 and v.co.x > 4 for v in e.verts)]
    l.append(na_malha("chanfrar", {"mm": 1}, b, lambda b: bisel(b, uma), arestas_escolhidas(uma)))

    for nome, bm in [("caixa", cubo()), ("chapa", chapa())]:
        if nome == "caixa":
            ops.delete(bm, geom=de_cima(bm), context="FACES")
        for para, lado in [("dentro", -1), ("fora", 1), ("meio", 0)]:
            ob = objeto(bm)
            antes = [tabela(ob.data)]
            m = ob.modifiers.new("s", "SOLIDIFY")
            m.thickness, m.offset, m.use_even_offset = 1.5, lado, True
            m.use_quality_normals = True
            l.append(linha("dar_espessura", {"mm": 1.5, "para": para}, antes, [feito(ob)]))

    # Duas tampas separadas, ligadas pela borda.
    def argolas():
        def faz(b):
            ops.create_circle(b, segments=16, radius=5, cap_ends=True)
            de_baixo = b.verts[:]
            ops.reverse_faces(b, faces=b.faces[:])
            r = ops.create_circle(b, segments=16, radius=5, cap_ends=True)
            ops.translate(b, verts=r["verts"], vec=(0, 0, 8))
            assert len(de_baixo) == 16
        return nova(faz)

    l.append(na_malha("ligar_bordas", {}, argolas(), lambda b: ops.bridge_loops(b, edges=b.edges[:])))

    def furada():
        b = cubo()
        ops.delete(b, geom=de_cima(b), context="FACES")
        return b

    def tampar(b):
        ops.holes_fill(b, edges=[e for e in b.edges if e.is_boundary], sides=0)

    l.append(na_malha("preencher", {}, furada(), tampar))
    l.append(na_malha("preencher_buracos", {"max_perimetro_mm": 50, "suavizar_iter": 0}, furada(),
                      tampar))

    def casco(b):
        r = ops.convex_hull(b, input=b.verts[:])
        sobra = {g for g in r["geom_interior"] + r["geom_unused"]
                 if isinstance(g, bmesh.types.BMVert)}
        ops.delete(b, geom=[f for f in b.faces if f not in set(r["geom"])], context="FACES_ONLY")
        ops.delete(b, geom=list(sobra), context="VERTS")

    b = triangular(cubo())
    r = ops.create_cube(b, size=4)
    ops.translate(b, verts=r["verts"], vec=(12, 0, 5))
    ops.triangulate(b, faces=b.faces[:])
    l.append(na_malha("envoltoria", {"no_lugar": True}, b, casco))
    return l


class FaceBM:
    """Uma face do bmesh com os nomes da face da malha."""

    def __init__(self, f):
        self.normal, self.center = f.normal, f.calc_center_median()


# ---------------------------------------------------------------- 5.8 cortar

@caso
def cortar():
    ops = bmesh.ops

    def plano(b, c, n, tira=None):
        r = ops.bisect_plane(b, geom=b.verts[:] + b.edges[:] + b.faces[:], plane_co=c, plane_no=n,
                             clear_outer=tira == "cima", clear_inner=tira == "baixo", dist=1e-5)
        if tira:
            ops.holes_fill(b, edges=[e for e in r["geom_cut"] if isinstance(e, bmesh.types.BMEdge)],
                           sides=0)
            ops.recalc_face_normals(b, faces=b.faces[:])

    def corte(tirar, bm=None, c=(0, 0, 4), n=(0.2, 0.1, 1)):
        p = {"plano": {"ponto": list(c), "normal": list(n)}, "tirar": tirar}
        return na_malha("cortar_plano", p, bm or triangular(cubo()),
                        lambda b: plano(b, c, n, None if tirar == "nada" else tirar))

    # Um cano cortado de lado: a tampa tem furo no meio.
    def cano():
        def faz(b):
            fora = ops.create_cone(b, segments=16, radius1=5, radius2=5, depth=10)["verts"]
            dentro = ops.create_cone(b, segments=16, radius1=3, radius2=3, depth=10)["verts"]
            ops.reverse_faces(b, faces=[f for f in b.faces if f.verts[0] in set(dentro)])
            assert fora
            for z in (-5, 5):
                e = [e for e in b.edges if all(abs(v.co.z - z) < 1e-4 for v in e.verts)]
                ops.bridge_loops(b, edges=e)
            ops.recalc_face_normals(b, faces=b.faces[:])
        return triangular(nova(faz, sobe=5))

    l = [corte("nada"), corte("cima"), corte("baixo")]
    b = cano()

    def cortar_cano(b):
        r = ops.bisect_plane(b, geom=b.verts[:] + b.edges[:] + b.faces[:], plane_co=(0, 0, 4),
                             plane_no=(0, 0, 1), clear_outer=True, dist=1e-5)
        e = [e for e in r["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
        ops.bridge_loops(b, edges=e)
        ops.recalc_face_normals(b, faces=b.faces[:])

    l.append(na_malha("cortar_plano", {"plano": {"ponto": [0, 0, 4], "normal": [0, 0, 1]},
                                       "tirar": "cima"}, b, cortar_cano, solda=True))

    def subdividir(b):
        ops.subdivide_edges(b, edges=b.edges[:], cuts=1, use_grid_fill=True)

    l.append(na_malha("subdividir", {}, triangular(cubo()), subdividir))

    # A faca reta em cima da mesa é o corte por um plano só naquelas faces.
    b = triangular(chapa())

    def faca(b):
        ops.bisect_plane(b, geom=b.verts[:] + b.edges[:] + b.faces[:], plane_co=(0, 0.7, 0),
                         plane_no=(0.3, 1, 0), dist=1e-5)

    pontas = [[-5, 0.7 + 1.5, 0], [5, 0.7 - 1.5, 0]]
    l.append(na_malha("cortar_linha", {"linha": pontas, "direcao": [0, 0, -1]}, b, faca))

    b = triangular(chapa(2))
    dentro = [e for e in b.edges if not e.is_boundary
              and abs(e.verts[0].co.x - e.verts[1].co.x) > 1
              and abs(e.verts[0].co.y - e.verts[1].co.y) > 1][:1]
    escolha = arestas_escolhidas(dentro)
    l.append(na_malha("virar_aresta", {}, b, lambda b: ops.rotate_edges(b, edges=dentro),
                      escolha))

    # Dois cantos do topo sem aresta entre eles: a ligação corta a diagonal que existe.
    b = triangular(cubo())
    topo = [v for v in b.verts if v.co.z > 9]
    dois = next([v, w] for v in topo for w in topo if v != w
                and not any(w in e.verts for e in v.link_edges))
    l.append(na_malha("ligar_vertices",
                      {"de": arredondar(dois[0].co), "ate": arredondar(dois[1].co)}, b,
                      lambda b: ops.connect_vert_pair(b, verts=dois)))

    b = chapa()
    linha_do_meio = [e for e in b.edges if all(abs(v.co.x) < 1e-4 for v in e.verts)]
    l.append(na_malha("rasgar", {}, b, lambda b: ops.split_edges(b, edges=linha_do_meio),
                      arestas_escolhidas(linha_do_meio)))

    b = triangular(cubo())
    for v in b.verts:
        if v.co.x > 0:
            v.co.y *= 1.4
    for fica, sentido in [("direita", "-X"), ("esquerda", "X")]:
        c = b.copy()
        l.append(na_malha("simetrizar", {"plano_x": 0, "fica": fica}, c, lambda b, s=sentido:
                          ops.symmetrize(b, input=b.verts[:] + b.edges[:] + b.faces[:],
                                         direction=s, dist=1e-5)))
    return l


# ---------------------------------------------------------------- 5.9 arrumar

@caso
def arrumar():
    ops = bmesh.ops

    def partida():
        b = chapa()
        ops.split_edges(b, edges=[e for e in b.edges if all(abs(v.co.x) < 1e-4 for v in e.verts)])
        return b

    def soldar(b):
        ops.remove_doubles(b, verts=b.verts[:], dist=0.001)

    l = [
        na_malha("unir_por_distancia", {"mm": 0.001}, partida(), soldar),
        na_malha("limpar", {"mesclar_mm": 0.001}, partida(), soldar),
    ]

    b = triangular(chapa())
    perto = min(b.verts, key=lambda v: v.co.length)
    uma = [e for e in perto.link_edges if abs(e.other_vert(perto).co.x) > 1][:1]
    l.append(na_malha("colapsar", {}, b, lambda b: ops.collapse(b, edges=uma),
                      arestas_escolhidas(uma)))

    b = cubo()
    ops.subdivide_edges(b, edges=b.edges[:], cuts=3, use_grid_fill=True)

    def dissolver(b):
        ops.dissolve_limit(b, angle_limit=math.radians(5), verts=b.verts[:], edges=b.edges[:],
                           use_dissolve_boundaries=False)

    l.append(na_malha("dissolver", {"angulo_graus": 5}, b, dissolver))

    b = triangular(chapa())
    canto = [f for f in b.faces if f.calc_center_median().x > 2.5]
    l.append(na_malha("apagar", {}, b, lambda b: ops.delete(b, geom=canto, context="FACES"),
                      lambda me: faces_escolhidas(me, lambda f: f.center.x > 2.5)))

    b = triangular(cubo())
    ops.reverse_faces(b, faces=b.faces[2:7])
    l.append(na_malha("normais", {}, b, lambda b: ops.recalc_face_normals(b, faces=b.faces[:])))
    l.append(na_malha("normais", {"acao": "inverter"}, triangular(cubo()),
                      lambda b: ops.reverse_faces(b, faces=b.faces[:])))

    # Pedaço solto pequeno: no Blender, escolher os ligados e apagar.
    def com_farelo():
        b = triangular(cubo())
        r = ops.create_cube(b, size=0.5)
        ops.translate(b, verts=r["verts"], vec=(9, 0, 5))
        ops.triangulate(b, faces=b.faces[:])
        return b

    def sem_farelo(b):
        ops.delete(b, geom=[v for v in b.verts if v.co.x > 8], context="VERTS")

    l.append(na_malha("apagar_cascas_pequenas", {}, com_farelo(), sem_farelo))
    l.append(na_malha("remover_fragmentos", {}, com_farelo(), sem_farelo))

    b = triangular(cubo())
    furo = [f for f in b.faces if f.normal.z > 0.9][:1]
    ponto = [arredondar(f.calc_center_median()) for f in furo]
    l.append(na_malha("apagar_faces_pontos", {}, b,
                      lambda b: ops.delete(b, geom=furo, context="FACES"),
                      tabelas={"pontos": ponto}))
    return l


# ---------------------------------------------------------------- 5.10 superfície

@caso
def superficie():
    l = []

    def alisar(b, vezes, fator):
        """Cada ponto anda até o meio dos vizinhos, todos ao mesmo tempo."""
        for _ in range(vezes):
            for v, p in [(v, sum((e.other_vert(v).co for e in v.link_edges), Vector())
                          / len(v.link_edges)) for v in b.verts]:
                v.co = v.co.lerp(p, fator)

    b = triangular(cubo())
    bmesh.ops.subdivide_edges(b, edges=b.edges[:], cuts=2, use_grid_fill=True)
    triangular(b)
    l.append(na_malha("suavizar", {"iteracoes": 3, "fator": 0.4, "taubin": False}, b,
                      lambda b: alisar(b, 3, 0.4), so_pontos=True))

    b = triangular(cubo())
    bmesh.ops.subdivide_edges(b, edges=b.edges[:], cuts=2, use_grid_fill=True)
    triangular(b)
    for i, v in enumerate(b.verts):
        if v.co.z > 9.9:
            v.co.z += 0.3 * math.sin(i)

    def achatar(b):
        topo = [v for v in b.verts if v.co.z > 9]
        bmesh.ops.scale(b, verts=topo, vec=(1, 1, 0), space=Matrix.Translation((0, 0, -10)))

    escolha = {"modo": "vertice",
               "pontos": [[arredondar(v.co)] for v in b.verts if v.co.z > 9]}
    l.append(na_malha("achatar", {"ponto": [0, 0, 10], "normal": [0, 0, 1]}, b, achatar, escolha))

    for como, graus in [("liso", None), ("facetado", None), ("angulo", 40)]:
        ob = objeto(triangular(nova(lambda b: bmesh.ops.create_cone(
            b, cap_ends=True, segments=12, radius1=4, radius2=4, depth=10), sobe=5)))
        me = ob.data
        me.shade_smooth() if como != "facetado" else me.shade_flat()
        if graus:
            me.set_sharp_from_angle(angle=math.radians(graus))
        n = me.corner_normals
        cantos = [[arredondar(me.vertices[c.vertex_index].co), arredondar(n[c.index].vector)]
                  for c in me.loops]
        p = {"como": como, **({"graus": graus} if graus else {})}
        l.append(linha("sombrear", p, [tabela(me)], [], normais=cantos))
    return l


# ---------------------------------------------------------------- 5.11 e 5.12 modificadores

@caso
def modificadores():
    l = []

    def um(op, parametros, bm, tipo, outras=(), **campos):
        mais = {k: campos.pop(k) for k in ("so_pontos", "tolerancia", "solda", "imagem")
                if k in campos}
        ob = objeto(bm)
        antes = [tabela(ob.data)] + [tabela(o.data, o.name, o.matrix_world) for o in outras]
        m = ob.modifiers.new("m", tipo)
        for k, v in campos.items():
            alvo = m
            *caminho, k = k.split("__")
            for c in caminho:
                alvo = getattr(alvo, c)
            if k.startswith("eixo_"):
                getattr(alvo, k[5:])[0:3] = v
            else:
                setattr(alvo, k, v)
        depois = [feito(ob)] + [feito(o) for o in outras]
        l.append(linha(op, parametros, antes, depois, **mais))
        bpy.data.objects.remove(ob)

    meia = triangular(cubo())
    bmesh.ops.bisect_plane(meia, geom=meia.verts[:] + meia.edges[:] + meia.faces[:],
                           plane_co=(0, 0, 0), plane_no=(1, 0, 0), clear_outer=True)
    um("espelho", {"plano_x": 0}, meia, "MIRROR")
    um("repetir", {"vezes": 4, "passo": [12, 0, 3]}, cubo(), "ARRAY", count=4,
       use_relative_offset=False, use_constant_offset=True, constant_offset_displace=(12, 0, 3))
    um("subdividir_liso", {"niveis": 1}, triangular(cubo()), "SUBSURF", levels=1,
       use_limit_surface=False, so_pontos=True)
    um("subdividir_liso", {"niveis": 2}, triangular(cubo()), "SUBSURF", levels=2,
       use_limit_surface=False, so_pontos=True)
    um("subdividir_liso", {"niveis": 2}, triangular(chapa(2)), "SUBSURF", levels=2,
       use_limit_surface=False, so_pontos=True)

    # A imagem é uma rampa, e cada vértice cai no meio de um ponto dela.
    n = 8
    b = nova(lambda b: bmesh.ops.create_grid(b, x_segments=n - 1, y_segments=n - 1, size=5))
    uv = b.loops.layers.uv.new("UVMap")
    for f in b.faces:
        for c in f.loops:
            c[uv].uv = [(c.vert.co[k] / 10 + 0.5) * (n - 1) / n + 0.5 / n for k in (0, 1)]
    tons = [[(x * 30 + y * 5) % 256 for x in range(n)] for y in range(n)]
    img = bpy.data.images.new("rampa", n, n)
    img.colorspace_settings.name = "Non-Color"
    img.pixels = [c for y in range(n) for x in range(n) for c in [tons[y][x] / 255] * 3 + [1.0]]
    tex = bpy.data.textures.new("rampa", "IMAGE")
    tex.image, tex.use_interpolation = img, False
    # O arquivo de imagem começa pela linha de cima; o Blender, pela de baixo.
    um("deslocar_por_imagem", {"imagem": "rampa", "mm": 2, "tom_parado": 0.25}, triangular(b),
       "DISPLACE", texture=tex, texture_coords="UV", strength=2, mid_level=0.25,
       direction="NORMAL", imagem=tons[::-1])

    alvo = objeto(bola(6, 4), "Alvo")
    alto = chapa(6, 6)
    bmesh.ops.translate(alto, verts=alto.verts[:], vec=(0, 0, 14))
    um("projetar", {"em": "Alvo", "folga_mm": 0.5, "max_mm": 20}, alto.copy(), "SHRINKWRAP", [alvo],
       target=alvo, wrap_method="NEAREST_SURFACEPOINT", wrap_mode="ON_SURFACE", offset=0.5)
    um("projetar", {"em": "Alvo", "direcao": [0, 0, -1], "folga_mm": 0.5, "max_mm": 20}, alto,
       "SHRINKWRAP", [alvo], target=alvo, wrap_method="PROJECT", use_project_z=True,
       use_negative_direction=True, use_positive_direction=False, offset=0.5)
    bpy.data.objects.remove(alvo)

    g = bpy.data.lattices.new("g")
    g.points_u = g.points_v = g.points_w = 3
    g.interpolation_type_u = g.interpolation_type_v = g.interpolation_type_w = "KEY_LINEAR"
    og = bpy.data.objects.new("g", g)
    bpy.context.scene.collection.objects.link(og)
    # Os três pontos de cada lado vão de -1 a 1 antes da escala.
    og.scale, og.location = (2, 2, 8), (0, 0, 8)
    bpy.context.view_layer.update()
    for i, mm in [((1, 1, 2), (3, 0, 1)), ((2, 0, 1), (0, -2, 0))]:
        k = i[0] + 3 * (i[1] + 3 * i[2])
        p = g.points[k]
        p.co_deform = p.co_deform + Vector(mm[e] / og.scale[e] for e in range(3))
    um("gaiola", {"pontos": [3, 3, 3], "mover": [{"qual": [1, 1, 2], "mm": [3, 0, 1]},
                                                {"qual": [2, 0, 1], "mm": [0, -2, 0]}]},
       torre(), "LATTICE", object=og, so_pontos=True)

    giro = math.radians(60)
    um("torcer", {"graus": 60}, torre(), "SIMPLE_DEFORM", deform_method="TWIST", deform_axis="Z",
       angle=giro, so_pontos=True)
    um("afunilar", {"fator": 1.5}, torre(), "SIMPLE_DEFORM", deform_method="TAPER",
       deform_axis="Z", factor=0.5, so_pontos=True)
    um("dobrar", {"graus": 60, "eixo": "x", "para": "y"}, deitada(), "SIMPLE_DEFORM",
       deform_method="BEND", deform_axis="Z", angle=giro, so_pontos=True)

    # Curva em arco bem partido: a do Blender e a do motor andam pelo mesmo caminho.
    c = bpy.data.curves.new("c", "CURVE")
    c.dimensions = "2D"
    s = c.splines.new("POLY")
    pontos = [(20 * math.sin(a), 20 - 20 * math.cos(a), 0)
              for a in (math.radians(k) for k in range(0, 91))]
    s.points.add(len(pontos) - 1)
    for p, co in zip(s.points, pontos):
        p.co = (*co, 1)
    oc = bpy.data.objects.new("c", c)
    bpy.context.scene.collection.objects.link(oc)
    um("seguir_curva", {"curva": [arredondar(p) for p in pontos], "eixo": "x"}, deitada(), "CURVE",
       object=oc, deform_axis="POS_X", so_pontos=True, tolerancia=APROXIMADA)
    return l


def deitada():
    """A torre deitada em +X, com o começo em X = 0 e o meio em Z = 0."""
    b = torre()
    bmesh.ops.rotate(b, verts=b.verts[:], cent=(0, 0, 0), matrix=Matrix.Rotation(math.pi / 2, 3, "Y"))
    b.normal_update()
    return b


# ---------------------------------------------------------------- 5.13 e 5.14 de fora

@caso
def entrada():
    l = []

    def mexida(b):
        for i, v in enumerate(b.verts):
            v.co += Vector((math.sin(i), math.cos(i), 0)) * 0.3

    b = triangular(cubo())
    antes = [arredondar(v.co) for v in b.verts]
    c = b.copy()
    mexida(c)
    c.verts.ensure_lookup_table()
    depois = [arredondar(v.co) for v in c.verts]
    idx = list(range(len(antes)))
    l.append(na_malha("aplicar_posicoes", {}, b.copy(), mexida,
                      tabelas={"idx": idx, "v": depois, "v0": antes}))
    l.append(na_malha("mover_vertices_npz", {}, b.copy(), mexida,
                      tabelas={"idx": idx, "co": depois, "nverts": [len(antes)]}))
    l.append(na_malha("aplicar_escultura", {}, b.copy(), mexida, escultura=depois))

    # A mesma mudança numa peça 1,5 vezes maior.
    grande = b.copy()
    bmesh.ops.scale(grande, verts=grande.verts[:], vec=(1.5, 1.5, 1.5))

    def maior(b):
        bmesh.ops.scale(b, verts=b.verts[:], vec=(1 / 1.5,) * 3)
        mexida(b)
        bmesh.ops.scale(b, verts=b.verts[:], vec=(1.5,) * 3)

    l.append(na_malha("transferir_posicoes_escala", {"pivo": [0, 0, 0]}, grande, maior,
                      tabelas={"idx": idx, "v": depois, "v0": antes}))

    nova_ = em_malha(bola(4, 2))
    t = tabela(nova_)
    l.append(linha("substituir_malha_npz", {}, [tabela(em_malha(b))], [medida(nova_)],
                   tabelas={"V": t["p"], "F": t["t"]}))

    def somar(b):
        b.from_mesh(nova_)

    l.append(na_malha("inserir_casca_npz", {}, b.copy(), somar,
                      tabelas={"v": t["p"], "f": t["t"]}))
    return l


# ---------------------------------------------------------------- 5.5 objetos

@caso
def objetos():
    l = []

    def limpar():
        for o in bpy.data.objects[:]:
            bpy.data.objects.remove(o)

    def escolher(*obs):
        bpy.context.view_layer.update()
        for o in bpy.context.view_layer.objects:
            o.select_set(False)
        for o in obs:
            o.select_set(True)
        bpy.context.view_layer.objects.active = obs[0]

    def fim(nomes=None):
        """Peça a peça, com a origem de cada uma."""
        bpy.context.view_layer.update()
        obs = sorted(bpy.data.objects, key=lambda o: o.name)
        saida = []
        for k, o in enumerate(obs):
            d = feito(o, nomes[k] if nomes else None)
            d["origem"] = arredondar(o.matrix_world.translation)
            saida.append(d)
        return saida

    def par():
        limpar()
        a, b = objeto(cubo(), "A"), objeto(cubo(4), "B")
        b.location, b.rotation_euler = (12, 3, 5), (0.3, 0.2, 0.1)
        bpy.context.view_layer.update()
        return a, b

    def antes():
        return [{**tabela(o.data, o.name), "matriz": [
            [round(c, 9) for c in linha_] for linha_ in o.matrix_world]}
            for o in sorted(bpy.data.objects, key=lambda o: o.name)]

    a, b = par()
    x = antes()
    escolher(b)
    bpy.ops.object.duplicate()
    bpy.context.object.location += Vector((5, 0, 0))
    l.append(linha("duplicar", {"passo": [5, 0, 0]}, x, fim(), objeto="B"))

    a, b = par()
    x = antes()
    escolher(a, b)
    bpy.ops.object.join()
    l.append(linha("juntar", {}, x, fim()))

    limpar()
    duplo = cubo()
    bmesh.ops.create_cube(duplo, size=3, matrix=Matrix.Translation((20, 0, 0)))
    ob = objeto(duplo, "A")
    x = antes()
    escolher(ob)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.separate(type="LOOSE")
    bpy.ops.object.mode_set(mode="OBJECT")
    # Qual pedaço fica com o nome é escolha de cada programa: vai em ordem de tamanho.
    f = sorted(fim(), key=lambda d: -d["volume"])
    f[0]["nome"], f[1]["nome"] = "A", "A.001"
    l.append(linha("separar", {"por": "cascas"}, x, f))

    a, b = par()
    x = antes()
    escolher(b)
    bpy.ops.object.origin_set(type="ORIGIN_GEOMETRY", center="BOUNDS")
    l.append(linha("mudar_origem", {"para": [round(c, 9) for c in b.location]}, x, fim(),
                   objeto="B"))

    a, b = par()
    x = antes()
    escolher(b)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    l.append(linha("aplicar_transformacao", {}, x, fim(), objeto="B"))

    a, b = par()
    b.rotation_euler = (0, 0, 0)
    bpy.context.view_layer.update()
    x = antes()
    escolher(a, b)
    bpy.ops.object.align(align_mode="OPT_2", relative_to="OPT_1", align_axis={"X"})
    l.append(linha("alinhar", {"eixo": "x"}, x, fim()))

    a, b = par()
    x = antes()
    b.location.z -= min((b.matrix_world @ v.co).z for v in b.data.vertices)
    l.append(linha("apoiar_no_chao", {}, x, fim(), objeto="B"))

    a, b = par()
    x = antes()
    b.parent, b.matrix_parent_inverse = a, a.matrix_world.inverted()
    l.append(linha("parentear", {"pai": "A"}, x, fim(), objeto="B"))
    limpar()
    return l


# ---------------------------------------------------------------- 6 sólidos e conserto

def superficie_feita(ob, nome=None):
    """Como `feito`, e com os triângulos: a mesma forma pode sair em triângulos diferentes."""
    bpy.context.view_layer.update()
    e = ob.evaluated_get(bpy.context.evaluated_depsgraph_get())
    me = e.to_mesh()
    r = medida(me, nome or ob.name, ob.matrix_world) | tabela(me, nome or ob.name, ob.matrix_world)
    e.to_mesh_clear()
    return r


def bloco(lados, centro, graus=(0, 0, 0)):
    """Caixa girada em X, depois em Y, depois em Z, com o meio em `centro`."""
    bm = nova(lambda b: bmesh.ops.create_cube(b, size=1))
    m = Matrix.Translation(centro)
    for eixo, g in zip("ZYX", reversed(graus)):
        m = m @ Matrix.Rotation(math.radians(g), 4, eixo)
    bmesh.ops.transform(bm, matrix=m @ Matrix.Diagonal((*lados, 1)), verts=bm.verts[:])
    bm.normal_update()
    return bm


@caso
def solidos():
    l = []

    def um(op, parametros, bm, tipo, outra=None, na_cena=True, tabelas=None,
           tolerancia=EXATA, **campos):
        ob = objeto(bm)
        antes = [tabela(ob.data)]
        m = ob.modifiers.new("m", tipo)
        if outra:
            m.object = objeto(outra, "Outra")
            if na_cena:
                antes.append(tabela(m.object.data, "Outra"))
        for k, v in campos.items():
            setattr(m, k, v)
        mais = {"tabelas": tabelas} if tabelas else {}
        l.append(linha(op, parametros, antes, [superficie_feita(ob)], forma=True,
                       tolerancia=tolerancia, **mais))
        if na_cena and outra:
            l[-1]["objeto"] = "Peca"

    def conta(qual, a, b):
        nome = {"unir": "UNION", "subtrair": "DIFFERENCE", "intersectar": "INTERSECT"}[qual]
        um("booleana", {"conta": qual, "com": "Outra"}, a, "BOOLEAN", b,
           operation=nome, solver="EXACT")

    for qual in ("unir", "subtrair", "intersectar"):
        redonda = bola(4, 3)
        bmesh.ops.translate(redonda, verts=redonda.verts[:], vec=(3.1, 2.3, 4.7))
        conta(qual, cubo(), redonda)
        # Faces no mesmo plano: uma encosta de lado, e a outra entra rente ao chão.
        conta(qual, cubo(), bloco((6, 6, 4), (3, 1, 2)))
    conta("unir", cubo(), cubo(dx=10.0))
    conta("unir", cubo(), bloco((4, 4, 6), (1, 1, 13)))

    girada = {"forma": "caixa", "centro": [4, 1, 8], "dimensoes": [5, 6, 7],
              "rotacao_graus": [20, 35, 50], "suavizar_juncao_mm": 0}
    for op, nome in (("adicionar_forma", "UNION"), ("remover_forma", "DIFFERENCE")):
        um(op, girada, cubo(), "BOOLEAN", bloco((5, 6, 7), (4, 1, 8), (20, 35, 50)),
           na_cena=False, operation=nome, solver="EXACT")
    t = tabela(em_malha(bloco((4, 4, 6), (1, 1, 9))))
    um("fechar_npz", {}, cubo(), "BOOLEAN", bloco((4, 4, 6), (1, 1, 9)), na_cena=False,
       tabelas={"v": t["p"], "f": t["t"]}, operation="UNION", solver="EXACT")

    # Cortada por um plano torto, com tampa dos dois lados.
    ponto, normal = (0.5, 0, 6), (0.3, 0.2, 1)
    metades = []
    for nome, lado in (("cima", "clear_inner"), ("baixo", "clear_outer")):
        b = cubo()
        bmesh.ops.bisect_plane(b, geom=b.verts[:] + b.edges[:] + b.faces[:], plane_co=ponto,
                               plane_no=normal, **{lado: True})
        bmesh.ops.holes_fill(b, edges=b.edges[:], sides=0)
        bmesh.ops.recalc_face_normals(b, faces=b.faces[:])
        metades.append(superficie_feita(objeto(b, f"Peca.{nome}")))
    l.append(linha("dividir", {"ponto": ponto, "normal": normal, "nomes": ["cima", "baixo"]},
                   [tabela(em_malha(cubo()))], metades, forma=True))

    um("remesh_voxel", {"voxel_mm": 0.25}, bola(2, 4), "REMESH", tolerancia=APROXIMADA,
       mode="VOXEL", voxel_size=0.25)
    um("casca", {"parede_mm": 1.0, "voxel_mm": 0.2}, bola(3, 4), "SOLIDIFY",
       tolerancia=APROXIMADA, thickness=1.0, offset=-1.0, use_even_offset=True)
    picado = triangular(cubo())
    bmesh.ops.subdivide_edges(picado, edges=picado.edges[:], cuts=3, use_grid_fill=True)
    triangular(picado)
    um("decimar", {"razao": 0.25, "erro_max_mm": 0.01}, picado, "DECIMATE", ratio=0.25)

    # A tampa de cima falta: tapar o furo, e costurar uma tampa pronta.
    aberta = triangular(picado.copy())
    tampa = [f for f in aberta.faces if f.normal.z > 0.9
             and max(map(abs, f.calc_center_median().xy)) < 2.5]
    cantos = [[v.index for v in f.verts] for f in tampa]
    bmesh.ops.delete(aberta, geom=tampa, context="FACES_ONLY")
    antes = [tabela(em_malha(aberta))]
    bmesh.ops.holes_fill(aberta, edges=aberta.edges[:], sides=0)
    bmesh.ops.recalc_face_normals(aberta, faces=aberta.faces[:])
    depois = [superficie_feita(objeto(aberta))]
    l.append(linha("reparar_furos", {}, antes, depois, forma=True))
    l.append(linha("costurar_npz", {}, antes, depois, forma=True, tabelas={"f": cantos}))
    return l


# ---------------------------------------------------------------- 7.1 e 7.2 peças

@caso
def pecas():
    l = []

    def feita(bm, contas, nome="Peca"):
        """`bm` depois das contas de sólidos, uma por uma."""
        ob = objeto(bm, nome)
        for i, (qual, outra) in enumerate(contas):
            m = ob.modifiers.new(f"m{i}", "BOOLEAN")
            m.operation, m.solver, m.object = qual, "EXACT", objeto(outra, f"Conta{i}")
        return superficie_feita(ob)

    def feita_em(bm, qual, outra):
        """Uma conta só, que volta como BMesh para entrar em outra."""
        ob = objeto(bm, "Meio")
        m = ob.modifiers.new("m", "BOOLEAN")
        m.operation, m.solver, m.object = qual, "EXACT", objeto(outra, "Conta")
        bpy.context.view_layer.update()
        fim = bmesh.new()
        fim.from_object(ob, bpy.context.evaluated_depsgraph_get())
        return fim

    def tabelas(prefixo, bm):
        t = tabela(em_malha(bm))
        return {f"{prefixo}v": t["p"], f"{prefixo}f": t["t"]}

    def certo(op, parametros, antes, depois, **mais):
        l.append(linha(op, parametros, antes, depois, forma=True, **mais))

    # Um degrau: o lado alto passa do corte, e o baixo não.
    def degrau():
        bm = cubo()
        bmesh.ops.scale(bm, verts=[v for v in bm.verts if v.co.x > 0], vec=(1, 1, 0.4))
        return bm

    def acima(z):
        return bloco((40, 40, 40), (0, 0, z + 20))

    certo("separar_acima_de_z", {"para": "Alto", "z_corte": 6.0}, [tabela(em_malha(degrau()))],
          [feita(degrau(), [("DIFFERENCE", acima(6))]),
           feita(degrau(), [("INTERSECT", acima(6))], "Alto")])
    descida = bola(5, 4)
    bmesh.ops.translate(descida, verts=descida.verts[:], vec=(0, 0, -0.7))
    certo("achatar_base", {"altura_mm": 0.7}, [tabela(em_malha(bola(5, 4)))],
          [feita(descida, [("INTERSECT", acima(0))])])

    marca = bloco((4, 2, 2), (1, 1, 10), (0, 0, 25))
    for modo in ("DIFFERENCE", "UNION"):
        certo("gravar_npz", {"operacao": modo}, [tabela(em_malha(cubo()))],
              [feita(cubo(), [(modo, marca.copy())])], tabelas=tabelas("", marca))

    # O pedaço passa para a vizinha com 0,3 de vão nos lados que ficam na peça de origem.
    def vizinha():
        return bloco((10, 10, 10), (10, 0, 5))

    def tira(folga):
        return bloco(tuple(d - 2 * folga for d in (6, 4, 4)), (4, 0, 5))

    outra = tabela(em_malha(vizinha()), "Outra")
    forma = {"forma": "caixa", "centro": [4, 0, 5], "dimensoes": [6, 4, 4]}
    for folga in (0.0, 0.3):
        vai = feita_em(cubo(), "INTERSECT", tira(folga))
        certo("transferir_volume", {"para": "Outra", "formas": [forma], "folga_mm": folga},
              [tabela(em_malha(cubo())), outra],
              [feita(cubo(), [("DIFFERENCE", tira(0.0))]),
               feita(vizinha(), [("UNION", vai)], "Outra")], objeto="Peca")

    # A base fica com 0,2 de vão, metade de cada lado; o miolo dos efeitos sai do resto.
    base, fora = bloco((20, 20, 8), (0, 0, -0.1)), bloco((20, 20, 8.2), (0, 0, 0))
    perto = bloco((4, 20, 20), (5, 0, 5))
    certo("separar_pecas", {"folga_mm": 0.2, "nomes": {
              "personagem": "Peca", "proximos": "Perto", "base": "Base"}},
          [tabela(em_malha(cubo()))],
          [feita(cubo(), [("DIFFERENCE", fora.copy()), ("DIFFERENCE", perto.copy())]),
           feita(cubo(), [("INTERSECT", base.copy())], "Base"),
           feita(cubo(), [("DIFFERENCE", fora.copy()), ("INTERSECT", perto.copy())], "Perto")],
          tabelas={**tabelas("A_base_", base), **tabelas("A_resto_", fora),
                   **tabelas("P_", perto), "folga": [0.2], "nverts": [8]})
    return l


# ---------------------------------------------------------------- 5.1 e 5.2 seleção

@caso
def selecao():
    l = []

    def um(bm, modo, passos, inicio, faz):
        ob = objeto(triangular(bm))
        antes = [tabela(ob.data)]
        tipo = {"vertice": "VERT", "aresta": "EDGE", "face": "FACE"}[modo]
        editar(ob, tipo)
        lista = {"vertice": ob.data.vertices, "aresta": ob.data.edges, "face": ob.data.polygons}
        p = [v.co.copy() for v in ob.data.vertices]

        def meio(e):
            v = [e.index] if modo == "vertice" else list(e.vertices)
            return sum((p[i] for i in v), Vector()) / len(v)

        escritos = []
        for alvo in inicio:
            e = min(lista[modo], key=lambda e: (meio(e) - Vector(alvo)).length)
            e.select = True
            escritos.append("ponto:" + ",".join(str(c) for c in arredondar(meio(e))))
        bpy.ops.object.mode_set(mode="EDIT")
        faz()
        bpy.ops.object.mode_set(mode="OBJECT")
        l.append({"op": "selecionar", "modo": modo, "passos": escritos + passos, "antes": antes,
                  "tolerancia": EXATA,
                  "escolhidos": sorted(arredondar(meio(e)) for e in lista[modo] if e.select)})

    m = bpy.ops.mesh
    canto = [(-4, -4.4, 0)]
    um(chapa(6), "face", ["crescer"], canto, lambda: m.select_more(use_face_step=True))
    um(chapa(6), "vertice", ["crescer:2"], [(0, 0, 0)],
       lambda: [m.select_more(use_face_step=True) for _ in range(2)])
    um(chapa(6), "vertice", ["crescer:2", "encolher"], [(0, 0, 0)],
       lambda: [m.select_more(use_face_step=True) for _ in range(2)]
       + [m.select_less(use_face_step=True)])
    um(chapa(6), "face", ["inverter", "encolher"], canto,
       lambda: (m.select_all(action="INVERT"), m.select_less(use_face_step=True)))

    duplo = cubo()
    bmesh.ops.create_cube(duplo, size=3, matrix=Matrix.Translation((20, 0, 0)))
    um(duplo, "face", ["ligados"], [(5, 0, 5)], lambda: m.select_linked(delimit=set()))
    um(cubo(), "face", ["parecidos:normal,1"], [(0, 1, 10)],
       lambda: m.select_similar(type="FACE_NORMAL", threshold=0.01))
    um(cubo(), "aresta", ["parecidos:tamanho,0.01"], [(5, 5, 5)],
       lambda: m.select_similar(type="EDGE_LENGTH", threshold=0.01))
    um(chapa(3), "aresta", ["borda"], [],
       lambda: m.select_non_manifold(extend=True, use_wire=False, use_boundary=True,
                                     use_multi_face=False, use_non_contiguous=False,
                                     use_verts=False))
    um(cubo(), "aresta", ["viva:30"], [],
       lambda: m.edges_select_sharp(sharpness=math.radians(30)))
    espelhada = chapa(6)
    bmesh.ops.triangulate(espelhada, faces=espelhada.faces[:])
    um(espelhada, "vertice", ["espelho:0"], [(-5, -5, 0), (-1.7, 1.7, 0)],
       lambda: m.select_mirror(axis={"X"}, extend=True))
    return l


def tudo():
    """Todos os casos, na ordem do arquivo."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    return [{"nome": f"{nome} {i + 1}: {c['op']}", **c}
            for nome, f in CASOS.items() for i, c in enumerate(f())]


def escrever(casos):
    """Um caso por linha, para a comparação entre versões ser legível."""
    l = [json.dumps(c, ensure_ascii=False, separators=(",", ":")) for c in casos]
    return "[\n" + ",\n".join(l) + "\n]\n"


if __name__ == "__main__":
    # O Blender também escreve na tela: o que é dele vai para a saída de erros.
    saida = os.fdopen(os.dup(1), "w")
    os.dup2(2, 1)
    saida.write(escrever(tudo()))
    saida.close()
