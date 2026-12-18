# SceneLogic 受入台帳

対象は正式Scene v2の共通Rust処理。既存の検証記録は [test_report.md](../docs/test_report.md) に記載する。

| Case ID | 条件と期待値 | 実装・Fixture | 判定 |
| --- | --- | --- | --- |
| SL-OVERLAY-01 | 親・子・孫を登録順に展開し、同じSceneの別枝参照は別インスタンスとして残す。順序変更は展開順に反映する。 | `tests/document.rs` の `overlay_resolution_preserves_order_and_reports_reference_chain`、合成Scene | pass |
| SL-OVERLAY-02 | 同一配列内の重複、不正名、循環、未解決参照を拒否し参照列を報告する。 | 同上 | pass |
| SL-SCENE-FORMAT-01 | Scene v1/v3と旧生成PNG参照を拒否し、現在のScene v2で必要な参照診断を維持する。 | `tests/document.rs` の `retired_scene_versions_and_generated_sources_are_rejected` | pass |
| SL-OVERLAY-03 | ToolsとClientの実アダプターで同じ入力の重なり順、入力先、透明領域の振舞いが一致する。 | Tools側合成試験は実施済み。Client側の新規Overlay結線・比較検証待ち。 | not_run |
| SL-FORMAL-01 | 背景ボタンのSE・遷移を共通入力として処理し、付属テキストを正式出力で拒否する。 | `background_button_audio_is_shared_by_runtime_and_editor`、`formal_scene_accepts_background_button_and_rejects_preview_text` | pass |

検証は `cargo test --offline --all-targets` およびClippyで実施した。実素材・実端末・Clientとの描画比較は未実施。
