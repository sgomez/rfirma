//! Quién es probablemente la persona, por el nombre del titular de su certificado; ayuda a elegirse, no comprueba nada.

use icu_normalizer::DecomposingNormalizerBorrowed;

/// La única persona de `pending` cuyo nombre está entero en el del titular, sin mirar tildes, mayúsculas ni orden.
pub fn probably(holder: &str, names: &[String], pending: &[usize]) -> Option<usize> {
    let holder = words(holder);
    let mut fitting = pending
        .iter()
        .copied()
        .filter(|person| is_inside(words(&names[*person]), holder.clone()));
    fitting.next().filter(|_| fitting.next().is_none())
}

/// Si cada palabra del nombre está en el titular, tantas veces como se repita.
fn is_inside(name: Vec<String>, mut holder: Vec<String>) -> bool {
    !name.is_empty()
        && name.iter().all(|word| {
            holder
                .iter()
                .position(|owned| owned == word)
                .map(|at| holder.swap_remove(at))
                .is_some()
        })
}

fn words(name: &str) -> Vec<String> {
    let is_an_accent = |character: &char| ('\u{300}'..='\u{36f}').contains(character);
    DecomposingNormalizerBorrowed::new_nfd()
        .normalize_iter(name.chars())
        .filter(|character| !is_an_accent(character))
        .collect::<String>()
        .to_uppercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests;
