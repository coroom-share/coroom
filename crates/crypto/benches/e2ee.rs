use std::hint::black_box;
use std::time::{Duration, Instant};

use coroom_crypto::hpke::{self, PairwiseSecret, RecipientKey};
use coroom_crypto::input::{Channel, InputCipher, Role};
use coroom_crypto::{Identity, KeyPackageBundle, MediaKey, MediaKeyRing, RoomGroup};
use criterion::{Criterion, Throughput, criterion_group, criterion_main};

fn sframe(c: &mut Criterion) {
    let mut group = c.benchmark_group("sframe");
    for (name, size) in [("17KB", 17 * 1024), ("128KB", 128 * 1024)] {
        let ring = MediaKeyRing::new();
        ring.set_own_leaf(0).expect("leaf");
        ring.install_epoch(1, &[(0, MediaKey::new([7u8; 32]))])
            .expect("epoch");
        let mut encryptor = ring.encryptor();
        let mut decryptor = ring.decryptor();
        let frame = vec![0xa5u8; size];
        let mut sealed = Vec::with_capacity(size + 64);
        let mut opened = Vec::with_capacity(size + 64);
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_function(format!("encrypt+decrypt {name}"), |b| {
            b.iter(|| {
                encryptor
                    .encrypt_into(0, black_box(&frame), &mut sealed)
                    .expect("encrypt");
                let (_, payload) = decryptor
                    .decrypt_into(&sealed, &mut opened)
                    .expect("decrypt");
                black_box(payload.len());
            });
        });
    }
    group.finish();
}

fn hpke_bench(c: &mut Criterion) {
    let mut group = c.benchmark_group("hpke");
    let identity = Identity::generate().expect("identity");
    #[allow(unused_mut)]
    let mut recipients = vec![("X25519", RecipientKey::identity(identity.public_key()))];
    #[cfg(feature = "pq")]
    {
        let signed = hpke::signed_pq_key(&identity).expect("X-Wing key");
        recipients.push((
            "X-Wing",
            RecipientKey::from_signed_pq_key(identity.public_key(), &signed).expect("verify"),
        ));
    }
    for (name, recipient) in &recipients {
        group.bench_function(format!("seal+open {name}"), |b| {
            b.iter(|| {
                let sealed = hpke::seal(recipient, b"bench", b"aad", black_box(&[0x42u8; 64]))
                    .expect("seal");
                black_box(hpke::open(&identity, b"bench", b"aad", &sealed).expect("open"));
            });
        });
    }
    group.finish();
}

fn room_of_eight() -> (RoomGroup, RoomGroup) {
    let host_identity = Identity::generate().expect("identity");
    let mut host = RoomGroup::create(&host_identity).expect("group");
    let mut member: Option<RoomGroup> = None;
    for _ in 0..7 {
        let identity = Identity::generate().expect("identity");
        let (key_package, bundle) = KeyPackageBundle::generate(&identity).expect("key package");
        let change = host.add_member(&key_package).expect("add");
        if let Some(group) = member.as_mut() {
            group.process(&change.commit).expect("process");
        }
        let welcome = change.welcome.expect("welcome");
        let joined = RoomGroup::join(&welcome, bundle).expect("join");
        member.get_or_insert(joined);
    }
    (host, member.expect("member"))
}

fn mls(c: &mut Criterion) {
    let mut group = c.benchmark_group("mls");
    group.sample_size(30);
    let newcomer = Identity::generate().expect("identity");

    let (mut host, _member) = room_of_eight();
    group.bench_function("commit 8 members", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            for _ in 0..iters {
                let (key_package, _bundle) =
                    KeyPackageBundle::generate(&newcomer).expect("key package");
                let start = Instant::now();
                let change = host.add_member(black_box(&key_package)).expect("add");
                total += start.elapsed();
                let leaf = change.added.expect("added").leaf_index;
                host.remove_member(leaf).expect("remove");
            }
            total
        });
    });

    let (mut host, mut member) = room_of_eight();
    group.bench_function("process commit on a member", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            for _ in 0..iters {
                let (key_package, _bundle) =
                    KeyPackageBundle::generate(&newcomer).expect("key package");
                let change = host.add_member(&key_package).expect("add");
                let start = Instant::now();
                member
                    .process(black_box(&change.commit))
                    .expect("process add");
                total += start.elapsed();
                let leaf = change.added.expect("added").leaf_index;
                let removal = host.remove_member(leaf).expect("remove");
                member.process(&removal.commit).expect("process removal");
            }
            total
        });
    });
    group.finish();
}

fn input(c: &mut Criterion) {
    let secret = PairwiseSecret::new([0x5au8; 32]);
    let mut guest = InputCipher::from_pairwise(&secret, Role::Guest).expect("keys");
    let mut host = InputCipher::from_pairwise(&secret, Role::Host).expect("keys");
    let plaintext = [0x42u8; 64];
    let mut sealed = Vec::with_capacity(128);
    let mut opened = Vec::with_capacity(128);
    let mut seq = 0u64;
    c.bench_function("input/seal+open 64B", |b| {
        b.iter(|| {
            sealed.clear();
            guest
                .seal(Channel::Datagram, seq, black_box(&plaintext), &mut sealed)
                .expect("seal");
            black_box(
                host.open(&sealed, &mut opened)
                    .expect("open")
                    .plaintext
                    .len(),
            );
            seq += 1;
        });
    });
}

criterion_group!(benches, sframe, hpke_bench, mls, input);
criterion_main!(benches);
