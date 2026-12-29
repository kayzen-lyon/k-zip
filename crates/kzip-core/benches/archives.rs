//! Mesures reproductibles : `cargo bench -p kzip-core`.
//! Huit Mio en mémoire, moitié texte répétitif, moitié bruit. Rien ne touche le disque.

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use kzip_core::create::{MemoryOutput, Meta, WriteOptions, format_from_name, writer};
use kzip_core::{Archive, Control, Guard, Limits, Source};
use std::hint::black_box;
use std::time::Duration;

const SIZE: usize = 8 << 20;

fn content() -> Vec<u8> {
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let noise = std::iter::repeat_with(move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as u8
    });
    let text = b"Devis, facture, plan de chantier. ".iter().copied().cycle();
    text.take(SIZE / 2).chain(noise.take(SIZE / 2)).collect()
}

fn pack(name: &str, data: &[u8]) -> Vec<u8> {
    let out = MemoryOutput::default();
    let options = WriteOptions { format: format_from_name(name).expect("format"), ..WriteOptions::default() };
    let mut writer = writer(Box::new(out.clone()), &options).expect("création");
    let meta = Meta { path: "donnees.bin".into(), size: Some(data.len() as u64), ..Meta::default() };
    writer.file(&meta, &mut &data[..]).expect("écriture");
    writer.finish().expect("fin");
    out.into_bytes()
}

fn archives(c: &mut Criterion) {
    let data = content();
    let mut group = c.benchmark_group("archives");
    group.throughput(Throughput::Bytes(SIZE as u64)).sample_size(10).measurement_time(Duration::from_secs(3));
    for name in ["a.zip", "a.tar.zst", "a.7z"] {
        group.bench_function(format!("créer {name}"), |b| b.iter(|| pack(name, black_box(&data))));
        let packed = pack(name, &data);
        group.bench_function(format!("vérifier {name}"), |b| {
            b.iter(|| {
                let archive = Archive::open(Source::from_bytes(name, packed.clone())).expect("ouverture");
                let guard = Guard::new(Limits::default(), Control::default(), packed.len() as u64);
                archive.test(None, &guard).expect("lecture")
            });
        });
    }
    group.finish();
}

criterion_group!(benches, archives);
criterion_main!(benches);
