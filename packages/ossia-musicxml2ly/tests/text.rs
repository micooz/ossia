use super::*;

#[test]
fn titles_move_only_a_recognized_final_article_to_the_front() {
    for (title, expected) in [
        ("Waltz, The", "The Waltz"),
        ("Zauberflöte, die", "die Zauberflöte"),
        ("Valse, lente, La ", "La Valse, lente"),
        ("Sonata, Op. 2", "Sonata, Op. 2"),
        ("Prelude", "Prelude"),
    ] {
        assert_eq!(prepend_article(title), expected);
    }
}
