// Part, measure and note counts protect the exported score structure.
// Tags are required notation anchors. Detailed values live in the focused tests.
use super::check_structure;

fixture!(accidental_accent, 1, 1, 4, "beam");
fixture!(accidental_ancient, 1, 5, 15);
fixture!(accidental_broken_tie_spacing, 1, 3, 7, "tied");
fixture!(accidental_cautionary_script_placement, 1, 1, 4);
fixture!(accidental_clef_change, 1, 1, 6);
fixture!(accidental_collision, 1, 1, 2);
fixture!(accidental_fingering_collision, 1, 1, 4, "fingering");
fixture!(accidental_grouping, 1, 2, 10);
fixture!(accidental_piano, 1, 1, 6);
fixture!(accidental_placement, 1, 4, 44);
fixture!(accidental_placement_padding, 1, 2, 4);
fixture!(accidental_placement_samepitch, 1, 1, 12);
fixture!(accidental_suggestions, 1, 3, 9);
fixture!(accidental_unbroken_tie_spacing, 1, 4, 19, "tied");
fixture!(add_grace_property, 3, 3, 6, "grace");
fixture!(add_stem_support, 1, 6, 36, "beam", "fingering");
fixture!(allow_break, 1, 10, 40);
fixture!(alternative_mmrest, 1, 4, 4, "repeat", "ending");
fixture!(ambitus, 3, 3, 6);
fixture!(ambitus_ottava, 1, 1, 3, "octave-shift");
fixture!(ambitus_percussion_staves, 1, 1, 3, "unpitched");
fixture!(ambitus_pitch_ordering, 1, 1, 3);
fixture!(ambitus_skip_at_start, 1, 3, 4);
fixture!(ambitus_slur, 1, 1, 2, "slur");
fixture!(approximate_pitch, 1, 2, 10);
fixture!(approximate_pitch_chord_repeat, 1, 1, 4);
fixture!(approximate_pitch_head_direction_default, 1, 10, 67);
fixture!(approximate_pitch_head_direction_tweak, 1, 4, 12);
fixture!(approximate_pitch_tie, 1, 2, 4, "tied");
fixture!(approximate_pitch_var, 1, 1, 3);
fixture!(arpeggio_collision, 1, 1, 16, "arpeggiate");
fixture!(arpeggio_no_overshoot, 1, 6, 25, "arpeggiate");
fixture!(arpeggio_no_staff_symbol, 1, 1, 2, "arpeggiate");
fixture!(arpeggio_span_one_staff, 1, 1, 3, "arpeggiate");
fixture!(
    arpeggio_span_one_staff_collision,
    1,
    1,
    20,
    "arpeggiate",
    "beam"
);
fixture!(auto_beam, 1, 8, 14, "beam", "tied");
fixture!(auto_beam_beaming_override, 1, 2, 16, "beam");
fixture!(auto_beam_breathe, 1, 2, 16, "beam");
fixture!(auto_beam_exceptions, 1, 5, 114, "beam");
fixture!(auto_beam_no_beam, 1, 1, 4, "beam");
fixture!(auto_beam_ossia, 2, 2, 2);
fixture!(auto_beam_partial, 1, 1, 4, "beam");
fixture!(auto_beam_partial_grace, 1, 2, 11, "grace", "beam");
fixture!(auto_beam_recheck, 1, 3, 28, "beam");
fixture!(auto_beam_triplet, 1, 1, 10, "beam", "tuplet");
fixture!(auto_beam_tuplets, 1, 1, 12, "beam", "tuplet");
fixture!(
    auto_beam_without_bar_lines,
    1,
    5,
    16,
    "beam",
    "repeat",
    "ending"
);
fixture!(auto_breaks, 1, 63, 63);
fixture!(auto_change, 1, 2, 9);
fixture!(auto_line_breaks, 1, 35, 35);
fixture!(auto_page_breaks, 1, 60, 60);
fixture!(autobeam_3_4_rules, 1, 11, 56, "beam");
fixture!(autobeam_nobeam, 1, 1, 8, "beam");
fixture!(autobeam_tuplet_recheck, 1, 1, 8, "beam", "tuplet");
fixture!(autochange_after_rest, 1, 1, 4);
fixture!(autochange_keep_with_tag, 1, 1, 2);
fixture!(autochange_relative, 1, 3, 12);
fixture!(autochange_turning_pitch, 1, 2, 8);
fixture!(automatic_polyphony_context_id, 1, 1, 6);
fixture!(automatic_polyphony_drumstaff, 1, 3, 28, "unpitched", "beam");
fixture!(automatic_polyphony_tabstaff, 2, 6, 14, "fret", "string");
fixture!(
    bar_check_parallel_alternative_ok,
    2,
    6,
    6,
    "repeat",
    "ending"
);
fixture!(bar_check_redefine, 1, 1, 2);
fixture!(bar_line_define_bar_glyph, 2, 4, 10);
fixture!(bar_line_define_bar_glyph_empty, 1, 2, 8);
fixture!(bar_line_define_bar_line, 2, 6, 18);
fixture!(bar_line_define_bar_line_empty, 1, 2, 8);
fixture!(bar_line_define_measure, 1, 1, 2);
fixture!(bar_line_define_section, 1, 1, 2);
fixture!(bar_line_manual_v_repeat, 1, 2, 2, "repeat");
fixture!(bar_line_omit, 1, 2, 8);
fixture!(bar_line_right_justified, 5, 25, 20, "rehearsal");
fixture!(bar_line_section, 1, 2, 6);
fixture!(bar_line_staff_symbol_height_override, 1, 1, 1);
fixture!(bar_line_submeasure_bars_off, 1, 12, 30, "time");
fixture!(bar_line_submeasure_grace, 2, 4, 28, "grace", "beam", "time");
fixture!(bar_lines, 13, 117, 130);
fixture!(bar_number, 1, 6, 6);
fixture!(bar_number_break_alignment_list, 1, 6, 6);
fixture!(bar_number_no_bar_line, 1, 4, 8, warning = "layout");
fixture!(bar_number_nobreak, 1, 2, 2);
fixture!(bar_number_staff_group_context, 3, 12, 4);
fixture!(bar_number_volta_repeat_end, 1, 4, 4, "repeat", "ending");
fixture!(beam_auto, 1, 45, 581, "beam");
fixture!(beam_auto_knee, 1, 1, 12, "beam");
fixture!(beam_beamlet_break, 1, 2, 6, "beam");
fixture!(beam_beamlet_grace, 1, 2, 4, "grace", "beam");
fixture!(beam_beat_grouping, 1, 2, 6, "beam");
fixture!(beam_break, 1, 2, 4, "beam");
fixture!(beam_break_no_bar, 1, 2, 8, "beam");
fixture!(beam_center_slope, 1, 4, 32, "beam");
fixture!(beam_collision_accidentals, 1, 1, 6, "beam");
fixture!(beam_collision_basic, 1, 8, 111, "beam");
fixture!(beam_collision_beamcount, 1, 2, 32, "beam");
fixture!(beam_collision_classic, 1, 5, 37, "beam");
fixture!(beam_collision_cross_staff2, 1, 1, 9, "beam");
fixture!(beam_collision_feasible_region, 1, 2, 12, "beam");
fixture!(beam_collision_flag, 1, 1, 4, "beam");
fixture!(beam_collision_large_object, 1, 1, 6, "beam");
fixture!(beam_collision_off, 1, 2, 16, "grace", "beam");
fixture!(beam_collision_opposite_stem, 1, 4, 64, "beam");
fixture!(beam_collision_prefatory_matter, 1, 4, 12, "beam");
fixture!(beam_collision_scaled_staff, 1, 1, 4, "beam");
fixture!(beam_collision_voice_only, 1, 1, 10, "beam");
fixture!(beam_concave, 1, 22, 104, "beam");
fixture!(beam_concave_chord, 1, 4, 33, "beam", "tied");
fixture!(beam_concave_damped, 1, 5, 25, "beam");
fixture!(beam_cross_staff, 1, 4, 23, "beam");
fixture!(beam_cross_staff_auto_knee, 1, 1, 6, "beam");
fixture!(beam_cross_staff_rest, 1, 2, 6, "beam");
fixture!(beam_cross_staff_script, 1, 1, 4, "beam");
fixture!(beam_cross_staff_slope, 1, 3, 11, "beam", "slur", "tied");
fixture!(beam_damp, 1, 1, 16, "beam");
fixture!(beam_default_lengths, 1, 1, 11, "beam");
fixture!(beam_extreme, 1, 2, 24, "beam", "tuplet");
fixture!(beam_feather_knee_stem_length, 1, 1, 8, "beam");
fixture!(beam_flat_retain_direction, 1, 1, 5, "beam");
fixture!(beam_forced_direction, 1, 1, 4, "beam");
fixture!(beam_french, 1, 2, 36, "beam", "fingering");
fixture!(beam_funky, 1, 1, 16, "beam");
fixture!(beam_funky_beamlet, 1, 1, 9, "beam");
fixture!(beam_isknee, 1, 1, 3, "beam");
fixture!(beam_knee_advanced, 1, 22, 296, "beam");
fixture!(beam_knee_different_levels, 1, 2, 24, "beam");
fixture!(beam_knee_gould, 1, 10, 132, "beam");
fixture!(beam_knee_stemlet, 1, 1, 7, "beam");
fixture!(beam_knee_symmetry, 1, 1, 8, "beam");
fixture!(beam_length, 1, 1, 8, "beam");
fixture!(beam_manual_beaming, 1, 1, 6, "beam");
fixture!(beam_multiple_cross_staff, 1, 1, 15, "beam");
fixture!(beam_multiplicity_over_rests, 1, 2, 28, "beam", "tied");
fixture!(beam_outside_beamlets, 1, 1, 6, "beam");
fixture!(beam_over_barline, 1, 2, 5, "beam");
fixture!(beam_position, 1, 1, 10, "grace", "beam");
fixture!(beam_quant_standard, 1, 24, 96, "beam");
fixture!(beam_quanting_32nd, 1, 7, 60, "beam");
fixture!(beam_quanting_horizontal, 1, 3, 40, "beam");
fixture!(beam_quanting_overhang, 1, 2, 13, "beam");
fixture!(beam_rest, 1, 1, 12, "beam");
fixture!(beam_rest_extreme, 1, 1, 52, "beam");
fixture!(beam_second, 1, 1, 6, "beam");
fixture!(beam_shortened_lengths, 1, 1, 17, "beam");
fixture!(beam_single_stem, 1, 1, 2, "beam");
fixture!(beam_skip, 1, 1, 3, "beam");
fixture!(beam_slope_stemlet, 1, 1, 6, "beam", "tuplet");
fixture!(
    beam_standard_french_compare,
    2,
    2,
    54,
    "beam",
    "tuplet",
    "slur",
    "fingering"
);
fixture!(
    beam_subdivide_cancelling_tuplets,
    1,
    3,
    30,
    "beam",
    "tuplet"
);
fixture!(beam_subdivide_compound_meter, 1, 2, 42, "beam", "time");
fixture!(beam_subdivide_duplets, 1, 6, 80, "beam", "tuplet");
fixture!(beam_subdivide_grace, 1, 1, 18, "grace", "beam");
fixture!(beam_subdivide_incomplete_beam, 1, 8, 90, "beam");
fixture!(beam_subdivide_max_limit, 1, 1, 64, "beam");
fixture!(beam_subdivide_nested_triplets, 1, 3, 72, "beam", "tuplet");
fixture!(beam_subdivide_pentadecuplet, 1, 1, 15, "beam", "tuplet");
fixture!(beam_subdivide_quarter_notes, 1, 1, 16, "beam");
fixture!(beam_subdivide_trailing_stem, 1, 4, 23, "beam");
fixture!(beam_subdivide_triplet_variants, 1, 4, 96, "beam", "tuplet");
fixture!(beam_subdivide_tuplet_boundaries, 1, 1, 23, "beam", "tuplet");
fixture!(
    beam_subdivide_tuplet_grace,
    1,
    2,
    54,
    "grace",
    "beam",
    "tuplet"
);
fixture!(beam_subdivide_tuplets, 1, 1, 24, "beam", "tuplet");
fixture!(beam_subdivision, 1, 2, 80, "beam", warning = "layout");
fixture!(beam_unconnected_beamlets, 1, 1, 2, "beam");
fixture!(beaming, 1, 5, 45, "beam", "tuplet");
fixture!(beaming_ternary_metrum, 1, 1, 8, "beam");
fixture!(beaming_tuplet_regular, 1, 1, 16, "beam", "tuplet");
fixture!(beamlet_point_toward_beat, 1, 1, 8, "beam");
fixture!(beamlet_test, 1, 6, 54, "beam", "tuplet");
fixture!(beams, 1, 2, 12, "beam");
fixture!(beat_performer, 2, 10, 190, "unpitched", "beam");
fixture!(bend_after, 1, 5, 18);
fixture!(bend_after_start_in_grace, 2, 4, 12, "grace");
fixture!(bend_dot, 1, 2, 2);
fixture!(
    bend_spanner_consecutive,
    2,
    28,
    70,
    "fret",
    "string",
    "grace"
);
fixture!(bend_spanner_exclude_notes, 2, 16, 146, "fret", "string");
fixture!(bend_spanner_line_break, 2, 4, 4, "fret", "string");
fixture!(bend_spanner_staff_size, 4, 4, 8, "fret", "string");
fixture!(bend_spanner_styles, 2, 26, 42, "fret", "string", "grace");
fixture!(
    bend_spanner_tied_notes,
    2,
    16,
    44,
    "fret",
    "string",
    "grace",
    "tied"
);
fixture!(break_alignment_anchor_alignment, 1, 3, 3, "rehearsal");
fixture!(break_alignment_anchors, 1, 3, 3, "rehearsal");
fixture!(break_alignment_dynamics_over_staff, 1, 2, 2);
fixture!(break_no_bar_key, 1, 1, 2, warning = "layout");
fixture!(breath_mark_type, 1, 2, 8);
fixture!(breathing_sign, 1, 6, 24);
fixture!(breathing_sign_custom_staff, 1, 1, 2);
fixture!(breathing_sign_tight_spacing, 1, 1, 1);
fixture!(caesura_alignment_multiple, 3, 3, 3);
fixture!(caesura_articulation_multiple, 1, 2, 4);
fixture!(caesura_over_span_bar_line, 6, 24, 32);
fixture!(caesura_over_span_bar_line_sorting, 1, 1, 2);
fixture!(caesura_script_multiple, 1, 2, 4);
fixture!(choirstaff_dynamics_spacing, 2, 2, 8, "dynamics");
fixture!(
    chord_X_align_on_main_noteheads,
    1,
    4,
    34,
    "slur",
    "tied",
    "wedge",
    "dynamics"
);
fixture!(chord_changes, 1, 10, 30, "harmony");
fixture!(
    chord_changes_alternative,
    1,
    4,
    15,
    "harmony",
    "repeat",
    "ending"
);
fixture!(chord_dots, 1, 1, 25);
fixture!(chord_name_11_entry, 1, 1, 20);
fixture!(chord_name_entry, 1, 28, 105);
fixture!(chord_name_exceptions, 1, 2, 18, "harmony");
fixture!(chord_names_bass, 1, 2, 28, "harmony");
fixture!(chord_names_in_grand_staff, 1, 1, 8, "harmony");
fixture!(chord_names_rests, 1, 3, 2, "harmony");
fixture!(chord_names_spanbar, 2, 4, 17, "harmony", "beam", "tied");
fixture!(chord_repetition_script_stack, 1, 1, 6, "fingering");
fixture!(chord_scripts, 1, 2, 12);
fixture!(chord_tremolo_single, 1, 3, 6, "tremolo");
fixture!(chord_voicings, 1, 16, 144, "harmony");
fixture!(chordnames_nochord, 1, 12, 24, "harmony", "fret", "string");
fixture!(chords_funky_ignatzek, 1, 15, 79, "harmony");
fixture!(clef_change_at_end, 1, 1, 1);
fixture!(clef_force, 1, 1, 1);
fixture!(clef_transposition_optional, 1, 3, 3);
fixture!(clef_transposition_visibility, 1, 6, 12);
fixture!(clef_unchanged, 1, 3, 3);
fixture!(cluster, 2, 6, 14, "beam");
fixture!(cluster_break, 2, 4, 8);
fixture!(cluster_style, 1, 8, 3);
fixture!(collision_dots, 1, 2, 16, "beam");
fixture!(collision_dots_invert, 1, 1, 12);
fixture!(collision_dots_move, 1, 2, 32, "beam");
fixture!(collision_dots_up_space_dotted, 1, 1, 9);
fixture!(collision_harmonic_no_dots, 1, 1, 3);
fixture!(collision_head_chords, 1, 2, 17, "beam");
fixture!(collision_head_solfa_fa, 1, 2, 8);
fixture!(collision_heads, 1, 1, 6);
fixture!(collision_manual, 1, 1, 12);
fixture!(collision_merge_differently_dotted, 1, 2, 24, "beam");
fixture!(collision_merge_differently_headed, 1, 2, 8);
fixture!(collision_merge_dots, 1, 1, 4, "beam");
fixture!(collision_mesh, 1, 2, 26, "tied");
fixture!(collision_seconds, 1, 5, 61);
fixture!(collision_single_head, 1, 2, 13);
fixture!(collision_whole, 1, 8, 16);
fixture!(collisions, 1, 15, 101);
fixture!(completion_rest, 1, 17, 18);
fixture!(compound_time_signatures, 1, 16, 225, "beam", "time");
fixture!(context_nested_staffgroup, 4, 4, 4);
fixture!(context_string_tuning, 2, 4, 16, "fret", "string");
fixture!(cross_staff_stems, 1, 2, 23, "beam", "tuplet", "wedge");
fixture!(dead_notes, 3, 12, 84, "fret", "string", "beam");
fixture!(divisi_staves, 3, 150, 800);
fixture!(dodecaphonic_no_repeat_partial, 1, 1, 4, "beam");
fixture!(dot_column_note_collision, 1, 3, 15);
fixture!(dot_column_rest_collision, 1, 1, 16, "beam");
fixture!(dot_column_vertical_positioning, 1, 1, 4, "beam");
fixture!(dot_dot_count_override, 1, 2, 7);
fixture!(dot_flag_collision, 1, 1, 8);
fixture!(dot_rest_beam_trigger, 1, 1, 8, "beam");
fixture!(dot_rest_horizontal_spacing, 1, 1, 2);
fixture!(dot_up_voice_collision, 1, 1, 3);
fixture!(dots, 1, 5, 28);
fixture!(duration_identifier_compressed, 1, 2, 4);
fixture!(duration_line_at_line_break, 2, 8, 4, "glissando");
fixture!(duration_line_break_align_group, 3, 36, 24);
fixture!(duration_line_magnified_staff, 5, 30, 180);
fixture!(duration_line_start_stop, 1, 14, 47, "arpeggiate");
fixture!(duration_line_styles, 1, 14, 14);
fixture!(duration_line_thickness_staff_sizes, 9, 243, 243);
fixture!(duration_line_tie, 1, 8, 8, "tied");
fixture!(dynamics_alignment_autobreak, 1, 6, 6, "wedge", "dynamics");
fixture!(dynamics_alignment_breaker, 1, 6, 6, "wedge", "dynamics");
fixture!(
    dynamics_alignment_breaker_linebreak,
    1,
    6,
    6,
    "wedge",
    "dynamics"
);
fixture!(
    dynamics_alignment_breaker_order,
    1,
    8,
    8,
    "wedge",
    "dynamics"
);
fixture!(
    dynamics_alignment_breaker_subsequent_spanner,
    1,
    4,
    4,
    "wedge",
    "dynamics"
);
fixture!(dynamics_alignment_no_line, 1, 4, 10, "wedge", "dynamics");
fixture!(
    dynamics_alignment_no_line_linebreak,
    1,
    2,
    4,
    "wedge",
    "dynamics"
);
fixture!(dynamics_broken_hairpin, 1, 5, 5, "wedge");
fixture!(dynamics_context_textspan, 2, 4, 4);
fixture!(dynamics_custom_text_spanner_postfix, 1, 4, 16, "wedge");
fixture!(dynamics_empty, 1, 1, 4, "pedal", "wedge", "dynamics");
fixture!(dynamics_glyphs, 1, 8, 8, "wedge", "dynamics");
fixture!(
    dynamics_hairpin_endpoint_alignment,
    1,
    49,
    98,
    "wedge",
    "dynamics"
);
fixture!(dynamics_hairpin_length, 1, 3, 10, "wedge", "dynamics");
fixture!(dynamics_line, 1, 8, 8, "wedge", "dynamics");
fixture!(dynamics_outside_staff_priority, 1, 1, 1);
fixture!(dynamics_rest_positioning, 1, 2, 4, "dynamics");
fixture!(dynamics_text_dynamics_context, 1, 4, 32, "dynamics");
fixture!(dynamics_text_left_text_alignment, 1, 2, 8, "wedge");
fixture!(dynamics_text_right_padding, 1, 1, 4, "wedge", "dynamics");
fixture!(
    dynamics_text_spanner_abs_dynamic,
    1,
    1,
    4,
    "wedge",
    "dynamics"
);
fixture!(dynamics_text_spanner_padding, 1, 2, 8, "wedge");
fixture!(dynamics_text_spanner_postfix, 1, 5, 20, "wedge");
fixture!(dynamics_unbound_hairpin, 1, 1, 1, "wedge");
fixture!(easy_notation, 1, 5, 9);
fixture!(easy_notation_accidentals, 1, 2, 6);
fixture!(empty_chord, 1, 3, 16, "beam", "slur", "wedge", "dynamics");
fixture!(ferneyhough_hairpins, 2, 24, 96, "wedge", "dynamics");
fixture!(figured_bass_durations, 1, 2, 8);
fixture!(figured_bass_ignore_rest, 1, 3, 12);
fixture!(figured_bass_script, 1, 1, 5);
fixture!(figured_bass_staff, 1, 1, 5);
fixture!(finger_chords, 1, 2, 32, "fingering");
fixture!(finger_chords_accidental, 1, 4, 33, "fingering");
fixture!(finger_chords_dot, 1, 2, 16, "fingering");
fixture!(finger_chords_order, 1, 1, 14, "fingering");
fixture!(
    finger_glide_spanner,
    1,
    2,
    22,
    "beam",
    "tuplet",
    "fingering"
);
fixture!(finger_glide_spanner_id, 1, 2, 10, "fingering");
fixture!(
    finger_glide_spanner_line_break_styles,
    11,
    44,
    44,
    "fingering"
);
fixture!(
    finger_glide_spanner_nested_line_break,
    1,
    8,
    14,
    "fingering"
);
fixture!(finger_glide_spanner_styles, 1, 9, 18, "fingering");
fixture!(fingering_adjacent_note_chord, 1, 3, 18, "fingering");
fixture!(fingering_adjacent_note_chord_new, 1, 6, 36, "fingering");
fixture!(fingering_column, 1, 2, 19, "fingering");
fixture!(fingering_column_snap_radius, 1, 1, 6, "fingering");
fixture!(fingering_cross_staff, 1, 1, 16, "beam", "fingering");
fixture!(fingering_directions, 1, 6, 12, "lyric", "fingering");
fixture!(fingering_no_stencil, 1, 2, 8, "fingering");
fixture!(fingering_y_offset_new, 1, 1, 3, "fingering");
fixture!(flageolet, 1, 1, 2);
fixture!(flags_in_scheme, 1, 2, 24, "grace", "slur");
fixture!(flags_straight, 1, 3, 36, "grace", "slur");
fixture!(flags_straight_stockhausen_boulez, 1, 2, 11, "grace", "slur");
fixture!(follow_voice_break, 1, 2, 2);
fixture!(follow_voice_consecutive, 1, 1, 4);
fixture!(
    fret_diagrams_capo,
    1,
    2,
    2,
    "harmony",
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_dot_color,
    1,
    4,
    16,
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_dots,
    1,
    6,
    6,
    "harmony",
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_fingering,
    1,
    8,
    8,
    "harmony",
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_fret_label,
    1,
    4,
    4,
    "harmony",
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_landscape,
    1,
    4,
    4,
    "harmony",
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_left_handed,
    1,
    6,
    6,
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_opposing_landscape,
    1,
    4,
    4,
    "harmony",
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_string_frets,
    1,
    2,
    2,
    "harmony",
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_string_thickness,
    1,
    5,
    5,
    "harmony",
    warning = "text without a plain-text representation"
);
fixture!(
    fret_diagrams_xo_label,
    1,
    3,
    3,
    "harmony",
    warning = "text without a plain-text representation"
);
fixture!(
    fretboard_chordchanges,
    1,
    8,
    36,
    "harmony",
    "fret",
    "string"
);
fixture!(glissando, 1, 3, 17, "glissando", "beam");
fixture!(glissando_accidental, 1, 11, 19, "glissando");
fixture!(glissando_broken, 1, 2, 2, "glissando");
fixture!(glissando_broken_multiple, 1, 10, 4, "glissando", "dynamics");
fixture!(glissando_chord_linebreak, 1, 2, 14, "glissando");
fixture!(glissando_cross_staff, 1, 2, 3, "glissando");
fixture!(glissando_cross_staff_broken, 1, 3, 3, "glissando");
fixture!(
    glissando_cross_staff_broken_several_systems,
    1,
    5,
    3,
    "glissando"
);
fixture!(glissando_dots, 1, 6, 16, "glissando");
fixture!(glissando_index, 1, 3, 6, "glissando");
fixture!(glissando_no_break, 1, 31, 61, "glissando");
fixture!(glissando_stencil_align_dir_y, 1, 2, 2, "glissando");
fixture!(grace, 1, 2, 23, "grace", "beam", "tuplet", "slur", "fermata");
fixture!(
    grace_alternative,
    1,
    4,
    17,
    "grace",
    "beam",
    "repeat",
    "ending"
);
fixture!(grace_auto_beam, 1, 1, 20, "grace", "beam");
fixture!(
    grace_auto_beam_engraver,
    2,
    20,
    140,
    "grace",
    "beam",
    "fermata"
);
fixture!(grace_bar_line, 1, 2, 4, "grace", "beam");
fixture!(grace_bar_number, 1, 2, 3, "grace");
fixture!(grace_beam, 1, 1, 12, "grace", "beam");
fixture!(grace_direction_polyphony, 1, 1, 3, "grace");
fixture!(grace_end, 1, 1, 3, "grace", "beam", warning = "grace");
fixture!(grace_music_override, 1, 1, 4, "grace");
fixture!(grace_nest1, 1, 1, 3, "grace");
fixture!(grace_nest2, 1, 1, 5, "grace");
fixture!(grace_nest3, 1, 3, 5, "grace");
fixture!(grace_nest4, 1, 1, 4, "grace");
fixture!(grace_nest5, 1, 1, 3, "grace");
fixture!(grace_staff_length, 1, 2, 5, "grace");
fixture!(grace_start, 1, 2, 6, "grace", "beam");
fixture!(grace_start_context, 5, 25, 9, "grace", "slur");
fixture!(grace_stem_length, 1, 1, 10, "grace", "beam");
fixture!(grace_stems, 1, 1, 5, "grace", "beam");
fixture!(grace_sync, 3, 3, 12, "grace", "beam", "slur");
fixture!(grace_unfold_repeat, 1, 10, 50, "grace");
fixture!(grace_volta_repeat, 1, 2, 8, "grace", "beam", "repeat");
fixture!(grace_volta_repeat_merge_barline, 1, 2, 3, "grace", "repeat");
fixture!(hairpin_arpeggio, 1, 1, 4, "arpeggiate", "wedge");
fixture!(hairpin_barline_break, 1, 4, 4, "wedge");
fixture!(hairpin_circled, 2, 30, 34, "wedge");
fixture!(hairpin_clef, 1, 2, 8, "wedge");
fixture!(hairpin_dashed, 1, 3, 7, "wedge");
fixture!(hairpin_key_signature, 1, 2, 8, "wedge");
fixture!(hairpin_neighboring_span_dynamics, 1, 6, 12, "wedge");
fixture!(hairpin_shorten_pair, 1, 8, 12, "tied", "wedge");
fixture!(hairpin_shorten_pair_circled_tip, 2, 12, 20, "tied", "wedge");
fixture!(hairpin_span_bar, 3, 9, 64, "wedge");
fixture!(hairpin_to_barline, 1, 2, 3, "wedge");
fixture!(hairpin_to_barline_mark, 1, 2, 5, "wedge");
fixture!(hairpin_to_rest, 1, 1, 2, "wedge", "dynamics");
fixture!(hara_kiri_alive_with, 2, 6, 9);
fixture!(hara_kiri_drumstaff, 3, 12, 24, "unpitched");
fixture!(hara_kiri_keep_previous_settings, 3, 12, 24);
fixture!(hara_kiri_staff, 1, 4, 24);
fixture!(hara_kiri_stanza_number, 1, 2, 6, "lyric", "beam");
fixture!(hara_kiri_tabstaff, 1, 4, 24, "fret", "string");
fixture!(harp_pedals_tweaking, 1, 3, 3);
fixture!(incipit, 1, 2, 5);
fixture!(incipit_modern, 1, 1, 4);
fixture!(incipit_other_context, 5, 10, 25);
fixture!(instrument_cue_name, 1, 3, 4);
fixture!(instrument_name_dynamic, 1, 6, 6, "wedge");
fixture!(instrument_name_groups, 8, 8, 10);
fixture!(instrument_name_hara_kiri, 1, 2, 2);
fixture!(instrument_name_markup, 1, 2, 2);
fixture!(instrument_name_partial, 1, 2, 2);
fixture!(instrument_name_volta, 1, 3, 3, "repeat", "ending");
fixture!(instrument_name_x_align, 3, 6, 6);
fixture!(key_signature_padding, 1, 1, 1);
fixture!(key_signature_scordatura, 1, 1, 8, "beam");
fixture!(key_signature_scordatura_persist, 1, 2, 8);
fixture!(key_signature_space, 2, 4, 10, "beam");
fixture!(keys, 1, 3, 6);
fixture!(laissez_vibrer_arpeggio, 1, 2, 12, "tied", "time");
fixture!(laissez_vibrer_tie_beam, 1, 2, 10, "beam", "tied", "time");
fixture!(laissez_vibrer_tie_head_direction, 1, 1, 2, "tied", "time");
fixture!(laissez_vibrer_ties, 1, 3, 28, "tied", "time");
fixture!(ledger_line_minimum, 1, 2, 12, "grace", "beam");
fixture!(ledger_line_shorten, 1, 5, 30, "beam");
fixture!(ledger_lines_dynamics, 1, 1, 5, "beam", "dynamics");
fixture!(ledger_lines_no_staff_lines, 1, 1, 2, warning = "layout");
fixture!(ledger_lines_non_merging, 1, 1, 4);
fixture!(ledger_lines_positioning, 1, 1, 4);
fixture!(ligature_bracket, 2, 4, 10);
fixture!(ligature_bracket_X_positions, 1, 4, 10);
fixture!(lyric_autoextender, 1, 8, 37, "lyric", "beam", "slur");
fixture!(
    lyric_autoextender_not_too_short,
    1,
    4,
    27,
    "lyric",
    "beam",
    "slur"
);
fixture!(
    lyric_autoextender_suppression_switch,
    1,
    2,
    16,
    "lyric",
    "beam",
    "slur"
);
fixture!(
    lyric_combine,
    3,
    6,
    62,
    "lyric",
    "grace",
    "beam",
    "tuplet",
    "slur"
);
fixture!(lyric_combine_in_sequential, 1, 1, 1, "lyric");
fixture!(lyric_combine_in_simultaneous, 1, 1, 1, "lyric");
fixture!(lyric_combine_new, 1, 2, 7, "lyric", "beam", "slur");
fixture!(lyric_combine_polyphonic, 1, 1, 12, "lyric");
fixture!(lyric_extender, 1, 2, 8, "lyric", "beam", "slur");
fixture!(lyric_extender_broken, 1, 5, 6, "lyric", "slur");
fixture!(lyric_extender_completion, 1, 3, 3, "lyric", "slur");
fixture!(lyric_extender_no_heads, 1, 2, 5, "lyric", "grace", "tied");
fixture!(lyric_extender_rest, 1, 6, 15, "lyric");
fixture!(lyric_extender_right_margin, 1, 2, 8, "lyric", "tied");
fixture!(lyric_hyphen, 1, 1, 4, "lyric", "slur");
fixture!(lyric_hyphen_break, 1, 5, 20, "lyric", "beam");
fixture!(lyric_hyphen_retain, 1, 2, 20, "lyric", "beam");
fixture!(lyric_hyphen_whiteout_color, 1, 4, 4, "lyric");
fixture!(
    lyric_ignore_melisma_alignment,
    1,
    1,
    4,
    "lyric",
    "beam",
    "slur"
);
fixture!(lyric_melisma_alignment, 1, 2, 8, "lyric", "slur");
fixture!(lyric_melisma_manual, 1, 2, 8, "lyric", "slur");
fixture!(lyric_melisma_melisma, 1, 1, 7, "lyric", "beam");
fixture!(lyric_phrasing, 1, 1, 10, "lyric", "beam", "slur");
fixture!(lyrics_after_grace, 1, 1, 3, "lyric", "grace", "slur");
fixture!(
    lyrics_aligned_above_stay_close_to_staff,
    2,
    8,
    32,
    "lyric",
    "slur"
);
fixture!(lyrics_bar, 2, 6, 6, "lyric");
fixture!(lyrics_melisma_beam, 1, 1, 6, "lyric", "beam");
fixture!(lyrics_pass_under_bar, 1, 2, 4, "lyric");
fixture!(lyrics_tenor_clef, 1, 1, 4, "lyric");
fixture!(magnifyMusic_dots_beamlets, 1, 1, 14, "lyric", "beam");
fixture!(magnifyMusic_laissez_vibrer_ties, 2, 2, 28, "tied", "time");
fixture!(
    magnifyMusic_phrasing_slurs,
    1,
    1,
    28,
    "lyric",
    "beam",
    "slur"
);
fixture!(magnifyMusic_repeat_ties, 2, 2, 28, "tied", "time");
fixture!(magnifyMusic_slurs, 1, 1, 28, "lyric", "beam", "slur");
fixture!(magnifyMusic_stem_beam_spacing, 1, 1, 28, "lyric", "beam");
fixture!(
    magnifyMusic_tablature_double_stems,
    1,
    3,
    9,
    "lyric",
    "fret",
    "string"
);
fixture!(magnifyMusic_text_interface, 1, 3, 3);
fixture!(magnifyMusic_ties, 4, 4, 112, "lyric", "beam", "tied");
fixture!(magnifyStaff_dots_beamlets, 1, 2, 12, "lyric", "beam");
fixture!(magnifyStaff_dynamics, 1, 1, 1);
fixture!(magnifyStaff_staff_line_thickness, 1, 5, 5, "lyric");
fixture!(
    magnifyStaff_tablature_double_stems,
    1,
    3,
    9,
    "lyric",
    "fret",
    "string"
);
fixture!(mark_align_priority, 1, 5, 5);
fixture!(mark_align_staff_context, 1, 4, 4);
fixture!(mark_align_staff_group_context, 4, 16, 4);
fixture!(mark_length_direction, 1, 6, 12, "rehearsal");
fixture!(mark_tracking_context, 2, 8, 8, "rehearsal");
fixture!(mark_tracking_sequence, 2, 14, 14, "rehearsal");
fixture!(measure_counter, 1, 13, 43);
fixture!(measure_counter_broken, 1, 3, 12, warning = "layout");
fixture!(measure_counter_compressed_mmrest, 1, 14, 14);
fixture!(measure_counter_grace, 1, 2, 6, "grace", "beam");
fixture!(measure_counter_spacing_pair, 1, 6, 6);
fixture!(measure_counter_staff_padding, 1, 4, 8);
fixture!(measure_grouping, 1, 5, 14, "tied");
fixture!(measure_grouping_all_moments, 1, 5, 18, "beam");
fixture!(measure_spanner, 1, 6, 6);
fixture!(measure_spanner_spacing_pair, 1, 3, 3);
fixture!(merge_mmrest_numbers_engraver, 3, 42, 84);
fixture!(
    merge_rests_engraver,
    1,
    16,
    138,
    "beam",
    "tuplet",
    "slur",
    "wedge",
    "dynamics"
);
fixture!(merge_rests_magnify_staff, 2, 48, 112);
fixture!(metronome_mark_loose_column, 2, 2, 7, "beam");
fixture!(metronome_marking, 1, 4, 5);
fixture!(metronome_marking_align_order, 1, 2, 2);
fixture!(metronome_marking_break_align, 1, 8, 8, "rehearsal");
fixture!(metronome_marking_staff_group_context, 3, 12, 5);
fixture!(metronome_parenthesized, 1, 2, 2);
fixture!(metronome_precision, 1, 7, 7);
fixture!(metronome_text, 1, 19, 19);
fixture!(midi_drums, 1, 2, 24, "unpitched", "beam");
fixture!(midi_dynamics, 1, 4, 16, "wedge", "dynamics");
fixture!(
    midi_lyric_barcheck,
    1,
    5,
    11,
    "lyric",
    "beam",
    "slur",
    "tied"
);
fixture!(midi_notes, 2, 4, 16);
fixture!(midi_pedal, 1, 1, 16, "pedal", "beam");
fixture!(midi_scales, 1, 60, 240);
fixture!(midi_transposition, 1, 1, 1);
fixture!(midi_unisons, 2, 2, 8);
fixture!(mm_rests2, 1, 67, 67);
fixture!(modal_transforms, 1, 5, 40, "beam", "slur");
fixture!(monochords, 1, 4, 28, "beam");
fixture!(multi_measure_rest, 1, 43, 43);
fixture!(multi_measure_rest_center, 1, 22, 22);
fixture!(multi_measure_rest_center2, 1, 2, 5);
fixture!(
    multi_measure_rest_create_context,
    1,
    2,
    2,
    "repeat",
    "ending"
);
fixture!(multi_measure_rest_grace, 2, 10, 14, "grace");
fixture!(multi_measure_rest_instr_name, 1, 2, 2);
fixture!(multi_measure_rest_multi_staff_center, 2, 2, 2);
fixture!(multi_measure_rest_number_threshold, 1, 10, 10);
fixture!(multi_measure_rest_spacing, 1, 40, 40);
fixture!(multi_measure_rest_staff_position, 1, 1, 1);
fixture!(multi_measure_rest_standard, 1, 6, 6);
fixture!(multiple_time_sig_settings, 1, 4, 28, "beam");
fixture!(music_function, 1, 1, 2);
fixture!(music_function_end_spanners, 1, 1, 6, "wedge");
fixture!(music_function_incomplete, 1, 1, 4);
fixture!(music_function_post_event, 1, 3, 3, "dynamics");
fixture!(music_function_string_markup, 1, 1, 3);
fixture!(music_map, 1, 2, 12, "beam", "wedge");
fixture!(music_map_articulations, 1, 1, 1, "dynamics");
fixture!(nested_fill_lines, 1, 1, 1);
fixture!(newaddlyrics, 2, 4, 10, "lyric");
fixture!(non_centered_bar_lines, 1, 3, 3);
fixture!(non_empty_text, 1, 2, 4);
fixture!(note_head_aiken, 1, 27, 45);
fixture!(note_head_attachment_mixed, 1, 2, 16);
fixture!(note_head_chord, 1, 2, 17);
fixture!(note_head_chord_layout_set_staff_size, 1, 1, 6);
fixture!(note_head_direction, 1, 2, 6);
fixture!(note_head_funk, 1, 27, 45);
fixture!(note_head_harmonic, 1, 1, 8);
fixture!(note_head_harmonic_dotted, 1, 2, 6);
fixture!(note_head_harmonic_whole, 2, 6, 72);
fixture!(note_head_sacred_harp, 1, 27, 45);
fixture!(note_head_shape_minor, 1, 12, 24);
fixture!(note_head_solfa, 1, 27, 45);
fixture!(note_head_southern_harmony, 1, 27, 45);
fixture!(note_head_style, 1, 64, 160);
fixture!(note_head_walker, 1, 28, 59, "beam");
fixture!(note_line, 1, 4, 13, "glissando", "beam");
fixture!(notehead_height, 1, 1, 4);
fixture!(optional_args, 1, 5, 17, "beam");
fixture!(optional_material_bar, 1, 2, 5);
fixture!(optional_material_bracket_positions_override, 1, 1, 4);
fixture!(optional_material_breath, 1, 3, 6);
fixture!(ottava, 1, 7, 27, "octave-shift");
fixture!(ottava_broken, 1, 6, 10, "octave-shift");
fixture!(ottava_edge, 1, 4, 16, "octave-shift");
fixture!(ottava_explicit_text, 1, 3, 3, "octave-shift");
fixture!(ottava_per_voice, 1, 2, 13, "octave-shift", "tied");
fixture!(ottava_skip, 1, 3, 2, "octave-shift");
fixture!(palm_mute, 2, 8, 68, "fret", "string", "beam");
fixture!(parallelmusic_partial, 2, 6, 13, "beam");
fixture!(parenthesize, 1, 1, 4);
fixture!(parenthesize_breakable, 1, 2, 2);
fixture!(parenthesize_horizontal_placement, 1, 1, 2);
fixture!(parenthesize_horizontal_spacing_tight, 1, 1, 3);
fixture!(parenthesize_laissezvibrer, 1, 1, 1, "tied", "time");
fixture!(parenthesize_markup, 1, 2, 8);
fixture!(parenthesize_notes_accidentals, 1, 1, 2);
fixture!(parenthesize_singlenotes_chords_rests, 1, 4, 19, "dynamics");
fixture!(parenthesize_spanners, 1, 24, 25, "wedge");
fixture!(parenthesize_time_based, 1, 3, 3);
fixture!(partial_no_create_context, 1, 2, 5);
fixture!(pedal_bracket, 1, 8, 35, "arpeggiate", "pedal", "beam");
fixture!(persian_accidental_glyphs, 1, 4, 16);
fixture!(phrasing_slur_dash, 1, 8, 32, "slur");
fixture!(phrasing_slur_slur_avoid, 1, 2, 16, "beam", "slur");
fixture!(polymetric_time_with_in_voice, 2, 4, 48, "beam");
fixture!(quote, 3, 3, 16, "beam", "dynamics");
fixture!(quote_during, 3, 3, 16, "beam", "dynamics");
fixture!(quote_overrides, 2, 4, 20, "grace", "slur");
fixture!(quote_transposition, 2, 2, 12, "beam");
fixture!(r#break, 1, 6, 6);
fixture!(rehearsal_mark_align, 1, 4, 4);
fixture!(rehearsal_mark_direction, 2, 2, 2, "rehearsal");
fixture!(rehearsal_mark_formatters, 1, 18, 18, "rehearsal");
fixture!(relative, 1, 8, 20);
fixture!(remove_empty_context_mod, 1, 2, 2);
fixture!(remove_empty_staves_dynamics, 1, 1, 1);
fixture!(remove_empty_staves_with_rests, 2, 6, 6);
fixture!(remove_layer_symbol, 5, 130, 400);
fixture!(repeat_line_break, 1, 7, 7, "repeat", "ending");
fixture!(repeat_tie, 1, 1, 7, "tied", "time");
fixture!(repeat_tie_parenthesize, 1, 1, 1, "tied", "time");
fixture!(
    repeat_tremolo_one_note_articulation,
    1,
    2,
    6,
    "tremolo",
    "dynamics"
);
fixture!(repeat_unfold_all, 1, 6, 9, "repeat", "ending");
fixture!(repeat_unfold_tremolo, 1, 4, 40, "beam");
fixture!(repeat_volta_body_simultaneous, 1, 1, 1, "repeat");
fixture!(repeat_volta_initial_grace, 1, 1, 2, "grace", "repeat");
fixture!(repeat_volta_one_alternative, 1, 3, 3, "repeat", "ending");
fixture!(repeat_volta_skip_alternatives, 1, 4, 4, "repeat", "ending");
fixture!(rest, 1, 6, 26);
fixture!(rest_avoid_note, 1, 1, 13, "beam");
fixture!(rest_collision_beam, 1, 1, 6, "beam");
fixture!(rest_collision_beam_note, 1, 1, 6, "beam");
fixture!(rest_collision_beam_quantized, 1, 1, 16, "beam");
fixture!(rest_collision_beam_restdir, 1, 1, 6, "beam");
fixture!(rest_collision_note_duration, 1, 2, 14);
fixture!(rest_on_nonstandard_staff, 5, 640, 730);
fixture!(rest_pitch, 1, 2, 15, "beam");
fixture!(rest_pitched_beam, 1, 1, 4, "beam");
fixture!(rest_polyphonic, 1, 2, 20);
fixture!(
    retrograde,
    1,
    3,
    24,
    "glissando",
    "tremolo",
    "beam",
    "slur",
    "tied",
    "wedge"
);
fixture!(
    script_accidental_collision,
    1,
    24,
    24,
    "fermata",
    "soft-accent"
);
fixture!(script_center_seconds, 1, 1, 4);
fixture!(script_collision, 1, 1, 6);
fixture!(script_horizontal_slur, 1, 2, 8, "slur", "fingering");
fixture!(script_shift, 1, 1, 4);
fixture!(script_shift_staccato, 1, 2, 8);
fixture!(script_stack_horizontal, 1, 1, 2, "arpeggiate", "fingering");
fixture!(script_stack_order, 1, 2, 8);
fixture!(script_stacked, 1, 1, 1);
fixture!(script_stem_tremolo, 1, 3, 3, "tremolo", "dynamics");
fixture!(script_tie_collision, 1, 17, 41, "tied");
fixture!(section_label_style, 2, 8, 9, "repeat");
fixture!(shape_other_curves, 1, 12, 26, "beam", "tied", "time");
fixture!(skip_music, 1, 4, 2);
fixture!(skip_of_length, 2, 16, 16, "tied");
fixture!(skiptypesetting_all_true, 1, 1, 1);
fixture!(skiptypesetting_multimeasurerest, 1, 3, 5);
fixture!(skiptypesetting_show_last, 1, 6, 6);
fixture!(skiptypesetting_tuplet, 1, 3, 14, "tuplet");
fixture!(slur_avoid, 1, 1, 2, "slur", "fermata");
fixture!(slur_clef, 1, 3, 4, "slur");
fixture!(slur_cross_staff, 1, 10, 35, "slur");
fixture!(slur_cross_staff_beam, 1, 1, 8, "beam", "slur");
fixture!(slur_dash, 1, 8, 32, "slur");
fixture!(slur_dot_collision, 1, 1, 2, "slur");
fixture!(slur_double, 1, 1, 8, "slur");
fixture!(slur_dynamics, 1, 2, 8, "slur", "wedge", "dynamics");
fixture!(slur_extreme, 1, 3, 36, "beam", "slur");
fixture!(slur_flag, 1, 1, 2, "slur");
fixture!(slur_grace, 1, 3, 15, "grace", "slur");
fixture!(slur_height_capping, 1, 2, 16, "beam", "slur");
fixture!(slur_inspect_quants, 1, 1, 4, "slur");
fixture!(slur_manual, 1, 1, 3, "slur");
fixture!(slur_nice, 1, 10, 30, "slur");
fixture!(slur_no_stem, 1, 1, 4, "slur");
fixture!(slur_rest, 1, 2, 9, "slur");
fixture!(slur_script, 1, 2, 8, "slur");
fixture!(slur_script_inside, 1, 2, 6, "slur");
fixture!(slur_shift_region, 1, 1, 4, "tuplet", "slur");
fixture!(slur_stroke_fingering_inside, 1, 2, 8, "slur");
fixture!(slur_symmetry, 2, 8, 56, "beam", "slur");
fixture!(slur_tie_control_points, 1, 2, 3, "slur", "tied");
fixture!(slur_tilt, 1, 3, 16, "beam", "slur");
fixture!(slur_tuplet, 1, 1, 3, "tuplet", "slur");
fixture!(
    slur_vertical_skylines,
    1,
    6,
    13,
    "beam",
    "slur",
    "tied",
    "dynamics"
);
fixture!(slur_vestigial_outside_staff_callback, 1, 1, 4, "slur");
fixture!(spacing_accidental, 1, 2, 12, "beam");
fixture!(spacing_accidental_rest, 1, 1, 3);
fixture!(spacing_accidental_staffs, 2, 2, 12, "beam");
fixture!(spacing_accidental_stretch, 1, 2, 12, "beam");
fixture!(spacing_accidental_tie, 1, 8, 29, "beam", "tied");
fixture!(spacing_bar_accidental, 1, 3, 4);
fixture!(spacing_bar_arpeggio, 1, 2, 3, "arpeggiate");
fixture!(spacing_bar_stem, 1, 3, 2);
fixture!(spacing_bar_whole_measure, 1, 6, 4);
fixture!(spacing_clef_first_note, 2, 2, 8, "beam");
fixture!(spacing_correction_accidentals, 1, 1, 4, "beam");
fixture!(spacing_empty_bar, 1, 11, 44);
fixture!(spacing_end_of_line, 1, 4, 8);
fixture!(spacing_ended_voice, 1, 1, 9);
fixture!(spacing_folded_clef, 2, 2, 9, "beam");
fixture!(spacing_folded_clef2, 2, 2, 6);
fixture!(spacing_folded_clef_cross_staff, 1, 1, 2, "beam");
fixture!(spacing_grace, 1, 1, 19, "grace", "beam");
fixture!(spacing_grace_duration, 1, 1, 7, "grace", "beam");
fixture!(spacing_horizontal_skyline, 1, 2, 9, "tied");
fixture!(
    spacing_horizontal_skyline_grace,
    1,
    2,
    6,
    "arpeggiate",
    "grace",
    "slur"
);
fixture!(spacing_knee, 1, 2, 12, "beam");
fixture!(spacing_knee_compressed, 1, 3, 48, "beam");
fixture!(spacing_loose_grace, 2, 2, 16, "grace", "beam");
fixture!(
    spacing_loose_grace_linebreak,
    1,
    1,
    10,
    "grace",
    warning = "layout"
);
fixture!(spacing_loose_polyphony, 1, 1, 6, "beam", "tuplet");
fixture!(spacing_mark_width, 1, 1, 1);
fixture!(spacing_measure_length, 1, 2, 2);
fixture!(spacing_multi_tuplet, 2, 2, 18, "beam", "tuplet");
fixture!(spacing_non_adjacent_columns1, 1, 1, 13, "beam");
fixture!(spacing_non_adjacent_columns2, 1, 1, 12, "beam");
fixture!(spacing_note_flags, 1, 1, 8, "beam");
fixture!(spacing_packed, 1, 2, 5, "beam");
fixture!(spacing_pair_omitted_item, 1, 1, 1);
fixture!(spacing_paper_column_padding, 1, 1, 2);
fixture!(spacing_proportional, 2, 4, 15, "beam", "tuplet");
fixture!(spacing_ragged_last, 1, 20, 20);
fixture!(spacing_rest, 1, 1, 7);
fixture!(spacing_section, 1, 5, 16, "beam");
fixture!(spacing_short_notes, 1, 5, 16, "beam");
fixture!(spacing_space_to_barline, 1, 5, 9);
fixture!(spacing_stem_bar, 1, 2, 4, "beam");
fixture!(spacing_stem_direction, 1, 1, 16);
fixture!(spacing_stem_same_direction, 1, 1, 20, "beam");
fixture!(spacing_stick_out, 1, 3, 3);
fixture!(
    spacing_strict_notespacing,
    2,
    4,
    18,
    "grace",
    "beam",
    "tuplet"
);
fixture!(spacing_strict_spacing_grace, 2, 2, 20, "grace", "beam");
fixture!(spacing_to_grace, 1, 4, 18, "grace", "beam");
fixture!(spacing_uniform_stretching, 2, 2, 21, "beam", "tuplet");
fixture!(span_bar_allow_span_bar, 2, 16, 112, "lyric", "beam");
fixture!(
    span_bar_articulation,
    1,
    3,
    9,
    "beam",
    "slur",
    "soft-accent"
);
fixture!(span_bar_spacing, 1, 3, 37, "beam");
fixture!(staccato_pos, 1, 10, 49, "beam");
fixture!(staff_add_at_linebreak, 2, 6, 4);
fixture!(staff_halfway, 1, 2, 6);
fixture!(staff_highlight_score, 2, 2, 2);
fixture!(staff_highlight_staffgroup, 2, 12, 62, "beam", "tied");
fixture!(staff_highlight_start_end, 1, 5, 22, "beam");
fixture!(staff_ledger_positions_dotted_notes, 1, 5, 15, "tied");
fixture!(staff_line_positions, 1, 2, 6);
fixture!(
    staff_mixed_size,
    2,
    6,
    24,
    "beam",
    "tuplet",
    "slur",
    "wedge",
    "dynamics"
);
fixture!(staff_online_symbol_absence, 1, 2, 5, "tied");
fixture!(staff_ossia_end_at_time_change, 2, 6, 4);
fixture!(staff_tweak, 2, 2, 12, "beam");
fixture!(stanza_number, 1, 1, 4, "lyric");
fixture!(stem_direction, 1, 1, 5, "beam", "slur", "tied");
fixture!(stem_direction_context, 1, 3, 12);
fixture!(stem_direction_context_bar_lines, 1, 4, 6, "repeat");
fixture!(stem_direction_context_pause, 1, 3, 18);
fixture!(stem_length, 1, 1, 5);
fixture!(stem_mensural, 1, 10, 80, "beam");
fixture!(stem_pure_height_beamed, 1, 1, 8, "beam");
fixture!(stem_shorten, 1, 6, 26);
fixture!(stem_stemlet, 1, 1, 6, "beam");
fixture!(stem_stemlet_whole, 1, 1, 1);
fixture!(stem_tremolo_cross_staff_beam, 1, 1, 8, "tremolo", "beam");
fixture!(stem_tremolo_forced_dir, 1, 1, 2, "tremolo");
fixture!(stem_tremolo_note_collision, 1, 1, 5, "tremolo", "grace");
fixture!(stem_tremolo_note_column, 1, 1, 8, "tremolo");
fixture!(stem_tremolo_position, 1, 2, 18, "tremolo", "beam");
fixture!(stem_tremolo_staff_space, 2, 4, 14, "tremolo", "beam");
fixture!(stems_clash_between_staves, 2, 2, 5);
fixture!(string_number, 1, 1, 10, "fingering");
fixture!(string_number_around_slur, 1, 2, 5, "slur");
fixture!(string_number_no_stencil, 1, 2, 8);
fixture!(string_number_styles, 1, 2, 4);
fixture!(stroke_fingering_no_stencil, 1, 2, 8);
fixture!(tablature, 2, 4, 20, "fret", "string");
fixture!(tablature_banjo, 1, 3, 16, "fret", "string");
fixture!(
    tablature_chord_repetition_finger,
    2,
    2,
    32,
    "fret",
    "string",
    "beam",
    "tied",
    "fingering"
);
fixture!(tablature_default_strings, 2, 4, 24, "fret", "string");
fixture!(tablature_dot_placement, 2, 2, 18, "fret", "string");
fixture!(
    tablature_double_stem_tremolo,
    1,
    1,
    1,
    "fret",
    "string",
    "tremolo"
);
fixture!(tablature_glissando, 2, 6, 22, "glissando", "fret", "string");
fixture!(
    tablature_grace_notes,
    2,
    10,
    48,
    "fret",
    "string",
    "grace",
    "slur"
);
fixture!(tablature_harmonic, 1, 1, 8, "fret", "string");
fixture!(
    tablature_harmonic_functions,
    2,
    12,
    62,
    "fret",
    "string",
    "octave-shift",
    "beam",
    "slur",
    "tied"
);
fixture!(tablature_letter, 1, 4, 20, "fret", "string");
fixture!(tablature_new_line_spacer, 1, 2, 2, "fret", "string");
fixture!(tablature_open_string_chord, 1, 2, 4, "fret", "string");
fixture!(tablature_open_string_handling, 1, 2, 4, "fret", "string");
fixture!(tablature_slide, 1, 1, 4, "glissando", "fret", "string");
fixture!(
    tablature_slurs_with_beams,
    3,
    6,
    60,
    "fret",
    "string",
    "beam",
    "slur"
);
fixture!(tablature_string_tunings, 1, 1, 4, "fret", "string");
fixture!(tablature_tie_behaviour, 2, 42, 144, "beam", "tied", "time");
fixture!(tag_filter, 3, 9, 16, "fingering");
fixture!(tenuto_priority, 1, 1, 4);
fixture!(text_end_mark_break_visibility, 1, 3, 3, "repeat");
fixture!(text_mark, 1, 5, 10, "repeat");
fixture!(text_mark_break_visibility, 1, 3, 6);
fixture!(text_mark_marklengthon, 1, 1, 3);
fixture!(text_script_vertical_skylines, 1, 4, 8);
fixture!(text_spanner, 1, 4, 4, "wedge");
fixture!(text_spanner_attachment_alignment, 2, 2, 10, "beam");
fixture!(text_spanner_full_rest, 1, 7, 7);
fixture!(text_spanner_override_order, 1, 2, 8);
fixture!(tie_accidental, 1, 1, 3, "tied");
fixture!(tie_broken, 1, 2, 9, "tied");
fixture!(tie_broken_minimum_length, 1, 2, 6, "beam", "tied");
fixture!(tie_broken_other_staff, 2, 4, 4, "tied");
fixture!(tie_chord, 1, 44, 312, "tied");
fixture!(tie_chord_broken_extremal, 1, 3, 6, "tied");
fixture!(tie_dash, 1, 8, 16, "tied");
fixture!(tie_direction_broken, 1, 3, 4, "tied");
fixture!(tie_direction_manual, 1, 1, 5, "slur", "tied");
fixture!(tie_dot, 1, 1, 8, "beam", "tied");
fixture!(tie_manual, 1, 1, 8, "tied");
fixture!(tie_manual_vertical_tune, 1, 1, 3, "tied");
fixture!(tie_pitched_trill, 1, 2, 2, "tied");
fixture!(tie_semi_single, 1, 3, 9, "tied", "time");
fixture!(tie_single, 1, 9, 42, "beam", "tied");
fixture!(tie_single_chord, 1, 1, 5, "tied");
fixture!(tie_single_manual, 1, 2, 8, "tied");
fixture!(time_beat_structure_duple, 1, 3, 90, "beam", "tuplet");
fixture!(
    time_beat_structure_fractional,
    1,
    4,
    81,
    "tuplet",
    "beam",
    "time"
);
fixture!(time_beat_structure_triple, 1, 3, 90, "beam", "tuplet");
fixture!(time_denominator_breve, 2, 6, 16, "time");
fixture!(time_signature_c, 1, 5, 6, "tuplet", "time");
fixture!(time_signature_note_flag_style, 1, 3, 3);
fixture!(time_signature_note_position, 1, 4, 4);
fixture!(time_signature_numbered, 1, 7, 11, "tuplet", "time");
fixture!(time_signature_numeric_and_default, 2, 6, 6);
fixture!(time_signature_settings_measure_structure, 1, 1, 15, "beam");
fixture!(time_signature_single_number, 1, 6, 8, "tuplet", "time");
fixture!(time_submeasure_structure, 1, 3, 150, "beam", "tuplet");
fixture!(trill_spanner_accidental, 1, 2, 4);
fixture!(trill_spanner_broken, 1, 3, 3);
fixture!(trill_spanner_direction, 1, 1, 4);
fixture!(trill_spanner_no_outside_staff_priority, 1, 1, 4);
fixture!(trill_spanner_pitched, 1, 1, 2);
fixture!(trill_spanner_pitched_consecutive, 1, 3, 12, "tied");
fixture!(trill_spanner_pitched_forced, 1, 2, 8);
fixture!(trill_spanner_scaled, 2, 4, 4);
fixture!(trill_spanner_to_barline, 1, 2, 2);
fixture!(tuplet_bracket_X_positions, 1, 3, 16, "beam", "tuplet");
fixture!(
    tuplet_bracket_avoid_fingering,
    1,
    1,
    2,
    "tuplet",
    "fingering"
);
fixture!(
    tuplet_bracket_avoid_scripts,
    1,
    1,
    3,
    "tuplet",
    "soft-accent"
);
fixture!(tuplet_bracket_avoid_string_number, 1, 1, 2, "tuplet");
fixture!(tuplet_bracket_cross_staff, 1, 1, 12, "beam", "tuplet");
fixture!(tuplet_bracket_direction, 1, 5, 27, "tuplet");
fixture!(
    tuplet_bracket_outside_staff_priority,
    1,
    1,
    12,
    "tuplet",
    "soft-accent"
);
fixture!(tuplet_bracket_vertical_skylines, 1, 1, 4, "tuplet");
fixture!(tuplet_bracket_visibility, 1, 4, 40, "beam", "tuplet");
fixture!(
    tuplet_full_length,
    1,
    2,
    14,
    "beam",
    "tuplet",
    warning = "layout"
);
fixture!(tuplet_full_length_extent, 1, 3, 9, "beam", "tuplet");
fixture!(tuplet_gap, 1, 1, 4, "tuplet");
fixture!(tuplet_long_spanner, 1, 2, 25, "beam", "tuplet");
fixture!(tuplet_misplaced, 1, 1, 1, "tuplet");
fixture!(tuplet_no_stems, 1, 1, 3, "fret", "string", "tuplet");
fixture!(tuplet_number_french_kneed_beams, 1, 1, 22, "beam", "tuplet");
fixture!(
    tuplet_number_kneed_beam_even_stem_count,
    1,
    2,
    16,
    "beam",
    "tuplet"
);
fixture!(
    tuplet_number_kneed_beam_ledger_lines,
    1,
    2,
    21,
    "beam",
    "tuplet"
);
fixture!(
    tuplet_number_kneed_beam_positions,
    1,
    1,
    12,
    "beam",
    "tuplet"
);
fixture!(tuplet_number_outside_staff_positioning, 1, 1, 3, "tuplet");
fixture!(
    tuplet_number_outside_staff_priority,
    1,
    1,
    9,
    "beam",
    "tuplet"
);
fixture!(
    tuplet_number_shift_along_kneed_beam,
    1,
    1,
    12,
    "beam",
    "tuplet"
);
fixture!(tuplet_number_slur_script, 1, 2, 4, "beam", "tuplet", "slur");
fixture!(tuplet_number_staffline, 1, 2, 30, "beam", "tuplet");
fixture!(tuplet_number_staffline_size10, 1, 2, 30, "beam", "tuplet");
fixture!(tuplet_number_staffline_size40, 1, 2, 30, "beam", "tuplet");
fixture!(tuplet_numbers_kneed_beams, 1, 2, 18, "beam", "tuplet");
fixture!(
    tuplet_numbers_kneed_beams_accidentals,
    1,
    1,
    20,
    "beam",
    "tuplet"
);
fixture!(tuplet_properties, 1, 3, 34, "beam", "tuplet");
fixture!(tuplet_set, 1, 2, 2);
fixture!(tuplet_slope, 1, 6, 31, "tuplet");
fixture!(tuplet_slur_tweaks, 1, 1, 20, "beam", "tuplet");
fixture!(tuplet_slurs, 1, 2, 22, "beam", "tuplet");
fixture!(tuplet_staffline_collision, 1, 2, 12, "tuplet");
fixture!(tuplet_subdivision, 1, 1, 24, "beam", "tuplet");
fixture!(tuplet_text_different_numbers, 1, 3, 12, "tuplet");
fixture!(tuplet_text_fraction_with_notes, 1, 2, 8, "tuplet");
fixture!(tuplet_text_note_appended, 1, 1, 12, "beam", "tuplet");
fixture!(tuplets, 1, 3, 24, "beam", "tuplet");
fixture!(voice_follower, 1, 2, 3);
fixture!(voices_command, 1, 4, 8, "tied");
fixture!(volta_bracket_add_volta_hook, 1, 4, 4, "repeat", "ending");
fixture!(
    volta_bracket_vertical_skylines,
    1,
    8,
    24,
    "repeat",
    "ending"
);
fixture!(volta_broken_left_edge, 1, 25, 25, "repeat", "ending");
fixture!(volta_markup_text, 1, 3, 6);
fixture!(volta_multi_staff, 4, 12, 12, "repeat", "ending");
fixture!(volta_multi_staff_inner_staff, 4, 12, 12, "repeat", "ending");
fixture!(volta_number_offset, 1, 3, 3, "repeat", "ending");
fixture!(volta_spec_in_alternative, 1, 2, 6, "fingering");
fixture!(volta_spec_ossia, 2, 4, 2, "repeat", "ending");
fixture!(volta_spec_set, 1, 2, 2);
fixture!(volta_spec_unfold_in_unfold, 1, 3, 24, "fingering");
fixture!(volta_spec_unused, 1, 1, 4, "fingering");
fixture!(volta_spec_volta_in_unfold, 1, 6, 12, "repeat", "ending");
fixture!(vowel_transition, 1, 2, 8, "lyric", "beam", "slur");
fixture!(vowel_transition_broken, 1, 6, 7, "lyric", "slur");
fixture!(
    vowel_transition_delayed_start,
    1,
    3,
    7,
    "lyric",
    "beam",
    "slur",
    "tied"
);
fixture!(vowel_transition_minimum_length, 1, 10, 18, "lyric", "slur");
fixture!(
    vowel_transition_offset_syllable,
    1,
    3,
    7,
    "lyric",
    "slur",
    "tied"
);
fixture!(vowel_transition_padding, 1, 6, 12, "lyric", "slur");
fixture!(vowel_transition_padding_broken, 1, 8, 16, "lyric", "tied");
fixture!(vowel_transition_right_margin, 1, 3, 9, "lyric");
fixture!(zero_staff_space, 1, 1, 1);
