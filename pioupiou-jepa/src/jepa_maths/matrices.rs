// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Produits de matrices de l'apprentissage du JEPA maths (04/12) : C ← α·op(A)·op(B) + β·C, en lignes.
//! Avec l'option `accelerer` sur Mac : Accelerate (cblas_sgemm). Sinon : boucles simples, mêmes formules.
//! Seul l'apprentissage s'en sert ; les réponses de Pioupiou ne passent jamais par ici.

#[cfg(all(feature = "accelerer", target_os = "macos"))]
#[link(name = "Accelerate", kind = "framework")]
unsafe extern "C" {
    fn cblas_sgemm(ordre: i32, ta: i32, tb: i32, m: i32, n: i32, k: i32, alpha: f32, a: *const f32, lda: i32, b: *const f32, ldb: i32, beta: f32, c: *mut f32, ldc: i32);
}

/// C (m×n) ← α·op(A)·op(B) + β·C ; op(A) est m×k, op(B) est k×n ; `ta`/`tb` : transposer A/B (rangées en lignes).
#[allow(clippy::too_many_arguments)]
pub(super) fn gemm(ta: bool, tb: bool, m: usize, n: usize, k: usize, alpha: f32, a: &[f32], b: &[f32], beta: f32, c: &mut [f32]) {
    if m == 0 || n == 0 { return; }
    #[cfg(all(feature = "accelerer", target_os = "macos"))]
    {
        let lda = if ta { m } else { k };
        let ldb = if tb { k } else { n };
        // 101 : rangées en lignes ; 111 : sans transposer, 112 : transposer.
        unsafe { cblas_sgemm(101, if ta { 112 } else { 111 }, if tb { 112 } else { 111 }, m as i32, n as i32, k as i32, alpha, a.as_ptr(), lda.max(1) as i32, b.as_ptr(), ldb.max(1) as i32, beta, c.as_mut_ptr(), n as i32); }
    }
    #[cfg(not(all(feature = "accelerer", target_os = "macos")))]
    {
        for i in 0..m {
            for j in 0..n {
                let mut s = 0f32;
                for l in 0..k {
                    let x = if ta { a[l * m + i] } else { a[i * k + l] };
                    let y = if tb { b[j * k + l] } else { b[l * n + j] };
                    s += x * y;
                }
                c[i * n + j] = alpha * s + beta * c[i * n + j];
            }
        }
    }
}
