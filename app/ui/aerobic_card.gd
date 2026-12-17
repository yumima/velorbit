class_name AerobicCard
extends PanelContainer
## Aerobic efficiency (R413) and the heart-rate drift (R416) on the Analysis tab, week by week or
## month by month. Hidden without endurance rides with heart rate.

var _efficiency: TrendChart = TrendChart.new()
var _drift_rows: VBoxContainer = VBoxContainer.new()
var _drift: TrendChart = TrendChart.new()


func _init() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	rows.add_child(UiTheme.caption(tr("Aerobic efficiency")))
	var about: Label = Label.new()
	about.text = tr(
		"Watts per heartbeat on your endurance rides. Rising: the same effort costs you less."
	)
	about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	about.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(about)
	_efficiency.unit = "W/bpm"
	_efficiency.custom_minimum_size = Vector2(0, 200)
	rows.add_child(_efficiency)
	_drift_rows.add_theme_constant_override("separation", 12)
	_drift_rows.add_child(UiTheme.caption(tr("Heart-rate drift")))
	var drift_about: Label = Label.new()
	drift_about.text = tr(
		"How much those watts per heartbeat fell by the second half. Up to 5 %: good endurance."
	)
	drift_about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	drift_about.add_theme_color_override("font_color", UiTheme.MUTED)
	_drift_rows.add_child(drift_about)
	_drift.unit = "%"
	_drift.signed_values = true
	_drift.custom_minimum_size = Vector2(0, 180)
	_drift_rows.add_child(_drift)
	rows.add_child(_drift_rows)
	add_child(rows)


## The weeks or months of `OrqwaApp.progress()`.
func show_progress(progress: Dictionary) -> void:
	var values: PackedFloat64Array = progress.get("efficiency", PackedFloat64Array())
	var known: bool = false
	for value: float in values:
		known = known or value >= 0.0
	visible = known
	var starts: PackedInt64Array = progress.get("start_unix_s", PackedInt64Array())
	var monthly: bool = progress.get("monthly", false)
	_efficiency.set_periods(starts, monthly)
	_efficiency.add_series(values, ChartKit.blue(), tr("Efficiency"), false, false)
	var drifts: PackedFloat64Array = progress.get("drift", PackedFloat64Array())
	_drift_rows.visible = false
	for value: float in drifts:
		_drift_rows.visible = _drift_rows.visible or not is_nan(value)
	_drift.set_periods(starts, monthly)
	_drift.add_series(drifts, ChartKit.crimson(), tr("Drift"), false, false)
