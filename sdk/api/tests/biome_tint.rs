use amml_abi::{AmmlStatus, ClientTick};
use amml_api::testing::FakeGame;
use amml_api::{ApiError, Area, BiomeTintSpec, TintLines};

const LUSH: &str = "minecraft:lush_caves";
const INVALID: ApiError = ApiError::Loader(AmmlStatus::INVALID_ARGUMENT);

fn serving() -> FakeGame {
    let fake = FakeGame::new();
    fake.offer::<ClientTick>();
    fake.offer_area(Area::RENDER_BIOME_TINT);
    fake.open_gate();
    fake
}

fn tint(biome: &str) -> Option<BiomeTintSpec<'_>> {
    Some(BiomeTintSpec { biome, color: [200, 120, 255], line_color: [1, 2, 3], lines: TintLines::Grid })
}

#[test]
fn a_tint_set_is_the_tint_the_loader_holds_until_the_clear() {
    let fake = serving();
    let tints = fake.ctx().biome_tint();

    assert_eq!(tints.set(tint(LUSH)), Ok(()));
    assert_eq!(fake.biome_tint(), Some((LUSH.to_string(), [200, 120, 255], [1, 2, 3], TintLines::Grid)));
    assert_eq!(tints.set(None), Ok(()));

    assert_eq!(fake.biome_tint(), None);
    assert_eq!(fake.biome_tint_calls(), 2);
}

#[test]
fn an_empty_name_is_an_invalid_argument() {
    let fake = serving();
    let tints = fake.ctx().biome_tint();

    assert_eq!(tints.set(tint("")), Err(INVALID));
    assert_eq!(tints.set(tint(&"b".repeat(129))), Err(INVALID));
    assert_eq!(fake.biome_tint_calls(), 0);
    assert_eq!(tints.set(tint(&"b".repeat(128))), Ok(()));
}

#[test]
fn a_refused_call_and_a_call_before_the_first_frame_change_nothing() {
    let fake = FakeGame::new();
    fake.offer_area(Area::RENDER_BIOME_TINT);
    let tints = fake.ctx().biome_tint();
    assert_eq!(tints.set(tint(LUSH)), Err(ApiError::NotReady));
    fake.open_gate();
    fake.refuse_biome_tint(true);

    assert_eq!(tints.set(tint(LUSH)), Err(ApiError::Refused));

    assert_eq!(fake.biome_tint(), None);
    assert_eq!(fake.biome_tint_calls(), 0);
}

#[test]
fn without_the_area_the_tint_is_not_available() {
    let fake = FakeGame::new();
    fake.open_gate();

    assert_eq!(fake.ctx().biome_tint().set(tint(LUSH)), Err(ApiError::NotAvailable));
}

#[test]
fn an_older_loader_gives_not_available() {
    let fake = FakeGame::with_v7_render();
    fake.offer_area(Area::RENDER_BIOME_TINT);
    fake.open_gate();

    assert_eq!(fake.ctx().biome_tint().set(tint(LUSH)), Err(ApiError::NotAvailable));
    assert_eq!(fake.biome_tint_calls(), 0);
}
