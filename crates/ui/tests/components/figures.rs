use coroom_ui::widget as ui;

#[test]
fn figures_reserve_every_digit() {
    let variants = ui::digit_variants("8:88");
    assert_eq!(variants.len(), 10);
    assert!(variants.contains(&"4:44".to_owned()));
    assert!(variants.contains(&"0:00".to_owned()));
    assert_eq!(ui::digit_variants("— ms"), vec!["— ms".to_owned()]);
    assert_eq!(ui::digit_variants("88,8 Mbit/s")[1], "11,1 Mbit/s");
}
