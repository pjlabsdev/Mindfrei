#!/usr/bin/env python3
"""Liest die Themenformen von EdrawMind (Contents/Config/ThemeShapeStyle.xml) und schreibt
crates/ui-egui/src/app/draw/edraw_geo.rs.
Aufruf: python3 packaging/edraw_shapes.py /Applications/EdrawMind.app/Contents/Config > crates/ui-egui/src/app/draw/edraw_geo.rs

Jede Koordinate ist (Bezug, Anteil): 1 = Anteil der Breite, 2 = Anteil der Höhe,
5 = Anteil der kürzeren Seite, 6 = Breite minus Anteil der kürzeren Seite, 7 = Höhe minus Anteil der kürzeren Seite."""
import sys
import xml.etree.ElementTree as ET
root = ET.parse(f'{sys.argv[1]}/ThemeShapeStyle.xml').getroot()

def f(x):
    s = f'{float(x):.5f}'.rstrip('0')
    return s + '0' if s.endswith('.') else s

def c(e, axis):
    if e is None or e.get('P') is None:
        return '(0, 0.0)'
    b = e.get('B') or ('1' if axis == 'x' else '2')
    return f'({b}, {f(e.get("P"))})'

out = ['//! Umrisse der Themenformen von EdrawMind (ThemeShapeStyle.xml).',
       '//! Erzeugt von packaging/edraw_shapes.py – nicht von Hand ändern.',
       '#![allow(clippy::approx_constant)]',
       '',
       'use super::edraw_shape::{Geo, Op};',
       '',
       'pub(super) const GEOS: &[Geo] = &[']
seen = set()
for g in root.findall('Geometries'):
    gid = int(g.get('ID'))
    if gid in seen:  # spätere Einträge mit gleicher Nummer sind Varianten für andere Anordnungen
        continue
    seen.add(gid)
    paths = []
    for gg in g.findall('Geometry'):
        ops = []
        for s in gg:
            X, Y = c(s.find('X'), 'x'), c(s.find('Y'), 'y')
            if s.tag == 'MoveTo':
                ops.append(f'Op::M({X}, {Y})')
            elif s.tag == 'LineTo':
                ops.append(f'Op::L({X}, {Y})')
            else:
                ops.append(f'Op::C({c(s.find("A"), "x")}, {c(s.find("B"), "y")}, {c(s.find("C"), "x")}, {c(s.find("D"), "y")}, {X}, {Y})')
        paths.append('&[' + ', '.join(ops) + ']')
    ins = ', '.join(f(g.get(k)) for k in ('Left', 'Top', 'Right', 'Bottom'))
    out.append(f'    Geo {{ id: {gid}, mode: {g.get("Mode")}, inset: [{ins}], ratio: {f(float(g.get("Width")) / float(g.get("Height")))}, paths: &[{", ".join(paths)}] }},')
out.append('];')
print('\n'.join(out))
