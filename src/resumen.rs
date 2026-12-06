//! Resumen de un año de gasto: presupuesto final y lo gastado mes a mes, para
//! el país, cada región y cada municipalidad. Es lo que queda de un año cuando
//! el sitio pasa al siguiente, y permite comparar con «a esta fecha el año pasado».

use crate::gasto::Pais;
use anyhow::Result;
use std::{collections::HashMap, fmt::Write, path::Path};

pub struct Cierre {
    pub presupuesto: f64,
    /// Gastado en cada mes; el índice 0 es enero.
    pub meses: [f64; 12],
}

impl Cierre {
    pub fn gastado(&self) -> f64 {
        self.meses.iter().sum()
    }
    /// Lo gastado hasta ese día del año: los meses completos más la parte
    /// proporcional del mes en curso (el MEF solo publica totales por mes).
    pub fn hasta(&self, mes: usize, dia: i64, dias_del_mes: i64) -> f64 {
        let completos: f64 = self.meses.iter().take(mes.saturating_sub(1)).sum();
        let en_curso = self.meses.get(mes.wrapping_sub(1)).copied().unwrap_or(0.0);
        completos + en_curso * (dia as f64 / dias_del_mes as f64).clamp(0.0, 1.0)
    }
}

/// Claves: "pais", "d04" (región, por código de departamento) y "m301234" (municipalidad, por unidad ejecutora).
pub type Resumen = HashMap<String, Cierre>;

pub fn de(pais: &Pais) -> Resumen {
    let mut r = Resumen::new();
    r.insert("pais".into(), Cierre { presupuesto: pais.total.total.presupuesto, meses: pais.total.meses });
    for (codigo, g) in &pais.deptos {
        r.insert(format!("d{codigo}"), Cierre { presupuesto: g.total.presupuesto, meses: g.meses });
        for m in &g.municipalidades {
            r.insert(format!("m{}", m.ejecutora), Cierre { presupuesto: m.total.presupuesto, meses: m.meses });
        }
    }
    r
}

pub fn escribir(ruta: &Path, r: &Resumen) -> Result<()> {
    let mut claves: Vec<&String> = r.keys().collect();
    claves.sort();
    let mut t = String::new();
    for k in claves {
        let c = &r[k];
        write!(t, "{k}\t{:.0}", c.presupuesto)?;
        for m in c.meses {
            write!(t, "\t{m:.0}")?;
        }
        t.push('\n');
    }
    std::fs::write(ruta, t)?;
    Ok(())
}

/// Devuelve un resumen vacío si el archivo no existe.
pub fn leer(ruta: &Path) -> Resumen {
    let mut r = Resumen::new();
    for linea in std::fs::read_to_string(ruta).unwrap_or_default().lines() {
        let mut f = linea.split('\t');
        let (Some(clave), Some(pim)) = (f.next(), f.next().and_then(|p| p.parse().ok())) else { continue };
        let mut meses = [0.0; 12];
        for m in meses.iter_mut() {
            *m = f.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        }
        r.insert(clave.to_string(), Cierre { presupuesto: pim, meses });
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn hasta_la_fecha() {
        let c = Cierre { presupuesto: 1200.0, meses: [100.0; 12] };
        assert_eq!(c.gastado(), 1200.0);
        assert_eq!(c.hasta(1, 0, 31), 0.0);
        assert_eq!(c.hasta(3, 15, 30), 250.0);
        assert_eq!(c.hasta(12, 31, 31), 1200.0);
    }
}
