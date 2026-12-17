class_name AnalysisTab
extends VBoxContainer
## The Analysis tab (R61): the active rider's power across their rides, for a period and in
## watts or watts per kilogram. The power curve (R62) shows the best power over every duration
## among the period's rides, against all rides or the period before, with the model fitted to it
## and the durations riders compare under their marks (R411); beside it the power profile (R414)
## sets the rider against a typical one. Under them, what each ride took (R415).
## Above them the period's totals against the period before (R412). Below: fitness, fatigue
## and form over the period's days (R64), the split of easy, moderate and hard riding (R412),
## the weeks' totals (R64), the progress of the best efforts and the FTP, with the FTP the rides
## show (R65), and aerobic efficiency (R413).

## The periods to choose from, in days (0: all rides).
# i18n-begin
const PERIODS: Array[Array] = [
	["Last 6 weeks", 42], ["Last 90 days", 90], ["Last 12 months", 365], ["All time", 0]
]
## What the period is compared with: the choice, and its name in the legend.
const COMPARISONS: Array[Array] = [
	["Against all time", "All time"], ["Against the period before", "The period before"]
]
## What the weekly bars show: totals, or the time in each zone stacked.
const WEEKLY: Array[String] = [
	"Time",
	"Distance",
	"Climbing",
	"Training stress",
	"Rides",
	"Time in power zones",
	"Time in heart-rate zones",
]
## How the time splits over intensities (`OrqwaApp.training_overview()`): name and meaning.
const PATTERNS: Dictionary[String, Array] = {
	"base": ["Base", "Nearly all of your riding was easy."],
	"pyramidal": ["Pyramidal", "More easy riding than moderate, and more moderate than hard."],
	"polarized": ["Polarized", "Easy riding first, and the rest hard rather than moderate."],
	"threshold": ["Threshold", "More moderate riding than easy or hard."],
	"high_intensity": ["High intensity", "More hard riding than easy or moderate."],
	"mixed": ["Mixed", "Easy riding first, with the rest split between moderate and hard."],
}
# i18n-end
const KM_PER_MILE: float = 1.609344
const METERS_PER_FOOT: float = 0.3048
## The durations shown as figures under the curve, in seconds (the records of R62).
const KEY_DURATIONS: Array[int] = [5, 60, 300, 1200, 3600]
## How much wider than its figures the curve must be to stand beside the profile (R94).
const CURVE_ROOM: float = 200.0

var _orqwa: OrqwaApp
var _period: OptionButton = OptionButton.new()
var _compare: OptionButton = OptionButton.new()
var _per_kg: CheckBox = CheckBox.new()
var _scroll: ScrollContainer = ScrollContainer.new()
## The sections under the heading, hidden without rides with power.
var _content: VBoxContainer = VBoxContainer.new()
var _empty: Label = Label.new()
var _chart: PowerCurveChart = PowerCurveChart.new()
var _legend: HBoxContainer = HBoxContainer.new()
var _figures: CurveFigures = CurveFigures.new(_chart)
## The fitted model's critical power and W′ (R411).
var _model: Label = Label.new()
## The period's totals (R412).
var _totals: ReflowGrid = ReflowGrid.new()
## What the totals' ▲ and ▼ compare with, beside the period's choice.
var _totals_about: Label = Label.new()
var _radar: RadarChart = RadarChart.new()
var _profile_legend: HFlowContainer = HFlowContainer.new()
## Where the rider is strongest and weakest.
var _profile_about: Label = Label.new()
## The rides' powers (R415), hidden without any, and the figures of the one pointed at.
var _rides_card: PanelContainer
var _rides: RideBars = RideBars.new()
var _ride_title: Label = Label.new()
var _ride_figures: HFlowContainer = HFlowContainer.new()
var _ride_powers: Array[Dictionary] = []
var _fitness: FitnessChart = FitnessChart.new()
## Fitness, fatigue and form today.
var _today: GridContainer = GridContainer.new()
## The split of the period's time over intensities (R412), hidden without power.
var _intensity_card: PanelContainer
var _pattern: Label = Label.new()
var _pattern_about: Label = Label.new()
var _intensity: IntensityBar = IntensityBar.new()
var _zones: ZoneRows = ZoneRows.new()
var _weekly_metric: OptionButton = OptionButton.new()
var _weekly: WeeklyBars = WeeklyBars.new()
var _zone_legend: HFlowContainer = HFlowContainer.new()
## The period's weeks as `OrqwaApp.weekly()` gives them, kept to switch what the bars show.
var _weeks: Array = []
var _imperial: bool = false
var _trend: TrendChart = TrendChart.new()
## Power per heartbeat (R413), hidden without endurance rides with heart rate.
var _efficiency_card: PanelContainer
var _efficiency: TrendChart = TrendChart.new()
## The FTP the best efforts show, and taking it as the rider's FTP.
var _estimate_row: HBoxContainer = HBoxContainer.new()
var _estimate_text: Label = Label.new()
var _estimate_button: Button = Button.new()


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa


## Reads the active rider's rides again, e.g. when the tab is shown or after a ride.
func refresh() -> void:
	if _orqwa == null:
		return
	var period: Array = PERIODS[_period.selected]
	var days: int = period[1]
	var previous: bool = _compare.selected == 1
	var per_kg: bool = _per_kg.button_pressed
	var curves: Dictionary = _orqwa.power_curves(days, previous, per_kg)
	var current: Array = curves.get("period", [])
	var compared: Array = curves.get("compare", [])
	# All rides against all rides would draw the same curve twice.
	if days == 0 and not previous:
		compared = []
	_empty.visible = current.is_empty() and compared.is_empty()
	_content.visible = not _empty.visible
	# Where the period holds every best, the two curves are one.
	if compared == current:
		compared = []
	_chart.unit = "W/kg" if per_kg else "W"
	_chart.clear()
	_chart.add_efforts(current, ChartKit.blue(), per_kg)
	_chart.add_efforts(compared, UiTheme.MUTED, per_kg)
	var model: Dictionary = {} if current.is_empty() else _orqwa.power_model(days, per_kg)
	_show_model(model, per_kg)
	var period_name: String = period[0]
	var comparison: Array = COMPARISONS[_compare.selected]
	var compare_name: String = "" if compared.is_empty() else comparison[1]
	_fill_legend(period_name, compare_name, not model.is_empty())
	_fill_figures(current, compared, per_kg)
	_fill_profile(_orqwa.power_profile(days, per_kg), period_name, per_kg)
	var bias_minutes: int = Time.get_time_zone_from_system().get("bias", 0)
	_fill_rides(_orqwa.ride_powers(days, bias_minutes, per_kg), per_kg)
	var loads: Dictionary = _orqwa.fitness(days, bias_minutes)
	var overview: Dictionary = _orqwa.training_overview(days, bias_minutes)
	_imperial = _orqwa.profile().get("units", "metric") == "imperial"
	var before: Dictionary = overview.get("before", {})
	var totals: Dictionary = overview.get("period", {})
	if days == 0:
		before = {}
	_fill_totals(totals, before)
	_fill_intensity(overview)
	_fitness.set_days(loads)
	var ramp: float = overview.get("ramp", 0.0)
	_fill_today(loads, ramp)
	_weeks = _orqwa.weekly(days, bias_minutes)
	_fill_weekly()
	var progress: Dictionary = _orqwa.progress(days, bias_minutes, per_kg)
	_fill_progress(progress, per_kg)
	_fill_efficiency(progress)
	_show_estimate(_orqwa.ftp_estimate())


func _init() -> void:
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	UiTheme.scroll_down_only(_scroll)
	# Room between the page and its scroll bar, which would cover the period's choice.
	_scroll.add_theme_constant_override("scrollbar_h_separation", 12)
	add_child(_scroll)
	# The period applies to every section; it scrolls away with them, a choice at the top of the
	# page rather than a bar over all of it. Each section has its own title.
	var page: VBoxContainer = VBoxContainer.new()
	page.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	page.add_theme_constant_override("separation", 16)
	_scroll.add_child(page)
	var header: HBoxContainer = HBoxContainer.new()
	header.add_theme_constant_override("separation", 16)
	_totals_about.text = tr("▲▼ Change from the same number of days before")
	_totals_about.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_totals_about.add_theme_color_override("font_color", UiTheme.MUTED)
	header.add_child(_totals_about)
	for period: Array in PERIODS:
		var period_name: String = period[0]
		_period.add_item(tr(period_name))
	_period.select(0)
	_period.item_selected.connect(func(_index: int) -> void: refresh())
	header.add_child(_period)
	page.add_child(header)

	_empty.text = tr(
		"No rides with power yet: your best efforts show here once you ride with power."
	)
	_empty.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_empty.add_theme_color_override("font_color", UiTheme.MUTED)
	_empty.hide()
	page.add_child(_empty)

	_content.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_content.add_theme_constant_override("separation", 16)
	page.add_child(_content)
	_totals.max_columns = 6
	_totals.add_theme_constant_override("h_separation", 24)
	_totals.add_theme_constant_override("v_separation", 12)
	_content.add_child(_card(_totals))
	_content.add_child(_power_card())
	_rides_card = _powers_card()
	_content.add_child(_rides_card)
	_content.add_child(_fitness_card())
	_intensity_card = _split_card()
	_content.add_child(_intensity_card)
	_content.add_child(_weekly_card())
	_content.add_child(_progress_card())
	_efficiency_card = _heart_card()
	_content.add_child(_efficiency_card)


## Power in one card (R62, R414): a row with what the curve is compared with and whether power is
## per kilogram, then the curve and the profile side by side.
func _power_card() -> PanelContainer:
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	var settings: HBoxContainer = HBoxContainer.new()
	settings.alignment = BoxContainer.ALIGNMENT_END
	settings.add_theme_constant_override("separation", 16)
	# Switches the curve, the profile and the progress.
	_per_kg.text = tr("Per kilogram")
	_per_kg.toggled.connect(func(_on: bool) -> void: refresh())
	settings.add_child(_per_kg)
	for comparison: Array in COMPARISONS:
		var choice: String = comparison[0]
		_compare.add_item(tr(choice))
	_compare.item_selected.connect(func(_index: int) -> void: refresh())
	settings.add_child(_compare)
	rows.add_child(settings)
	# The profile beside the curve, or under it in a small window (R94).
	var charts: ReflowGrid = ReflowGrid.new()
	charts.expand_room = CURVE_ROOM
	charts.add_theme_constant_override("h_separation", 32)
	charts.add_theme_constant_override("v_separation", 24)
	charts.add_child(_curve_column())
	charts.add_child(_profile_column())
	rows.add_child(charts)
	return _card(rows)


## The power curve (R62) with its legend and the key durations.
func _curve_column() -> VBoxContainer:
	var rows: VBoxContainer = VBoxContainer.new()
	rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rows.add_theme_constant_override("separation", 12)
	rows.add_child(UiTheme.caption(tr("Power curve")))
	var about: Label = Label.new()
	about.text = tr("The best power you held for each length of effort, from a sprint to hours.")
	about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	about.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(about)
	_legend.add_theme_constant_override("separation", 18)
	rows.add_child(_legend)
	_chart.custom_minimum_size = Vector2(0, 320)
	rows.add_child(_chart)
	_chart.marked = KEY_DURATIONS
	rows.add_child(_figures)
	_model.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_model.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_model.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(_model)
	return rows


## The power profile (R414): the rider's best per kilogram against a typical keen rider's.
func _profile_column() -> VBoxContainer:
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	rows.add_child(UiTheme.caption(tr("Power profile")))
	var about: Label = Label.new()
	# On one line: it sets the column's width, the curve beside it takes the rest.
	about.text = tr("Your best W/kg as a share of a typical keen cyclist's.")
	about.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(about)
	_profile_legend.add_theme_constant_override("h_separation", 18)
	rows.add_child(_profile_legend)
	_radar.custom_minimum_size = Vector2(380, 350)
	_radar.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rows.add_child(_radar)
	_profile_about.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_profile_about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_profile_about.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(_profile_about)
	return rows


## What each ride took (R415): average and normalized power against the FTP, and the figures of
## the ride pointed at, else of the latest.
func _powers_card() -> PanelContainer:
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	rows.add_child(UiTheme.caption(tr("Power of each ride")))
	var about: Label = Label.new()
	about.text = tr(
		"Normalized power counts hard stretches more. Near the average, you rode steadily."
	)
	about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	about.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(about)
	var legend: HBoxContainer = HBoxContainer.new()
	legend.add_theme_constant_override("separation", 18)
	legend.add_child(ChartKit.legend_key(tr("Average power"), ChartKit.blue()))
	legend.add_child(ChartKit.legend_key(tr("Normalized power"), ChartKit.crimson()))
	legend.add_child(ChartKit.legend_key(tr("FTP"), UiTheme.MUTED, true))
	rows.add_child(legend)
	_rides.custom_minimum_size = Vector2(0, 220)
	_rides.pointed.connect(_show_ride)
	rows.add_child(_rides)
	_ride_title.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_ride_title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	rows.add_child(_ride_title)
	_ride_figures.add_theme_constant_override("h_separation", 40)
	rows.add_child(_ride_figures)
	return _card(rows)


## Fitness, fatigue and form (R64) over the period's days, and where they stand today.
func _fitness_card() -> PanelContainer:
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	rows.add_child(UiTheme.caption(tr("Fitness, fatigue and form")))
	var about: Label = Label.new()
	about.text = (
		tr("Your training load from the rides' TSS: fitness over six weeks, fatigue over one.")
		+ " "
		+ tr("Form is fitness minus fatigue: fresh above zero, tired below it.")
	)
	about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	about.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(about)
	var legend: HBoxContainer = HBoxContainer.new()
	legend.add_theme_constant_override("separation", 18)
	# i18n-begin
	for entry: Array in [
		["Fitness", ChartKit.blue()],
		["Fatigue", ChartKit.crimson()],
		["Form", ChartKit.amber()],
		["Daily TSS", UiTheme.MUTED],
	]:
		# i18n-end
		var key_name: String = entry[0]
		var color: Color = entry[1]
		legend.add_child(ChartKit.legend_key(key_name, color))
	rows.add_child(legend)
	_fitness.custom_minimum_size = Vector2(0, 320)
	rows.add_child(_fitness)
	_today.columns = 4
	_today.add_theme_constant_override("h_separation", 40)
	rows.add_child(_today)
	return _card(rows)


## The period's weeks (R64): time, distance, climbing, TSS, rides or time in zones.
func _weekly_card() -> PanelContainer:
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	var title: HBoxContainer = HBoxContainer.new()
	var caption: Label = UiTheme.caption(tr("Weekly"))
	caption.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title.add_child(caption)
	for metric: String in WEEKLY:
		_weekly_metric.add_item(tr(metric))
	_weekly_metric.item_selected.connect(func(_index: int) -> void: _fill_weekly())
	title.add_child(_weekly_metric)
	rows.add_child(title)
	_weekly.custom_minimum_size = Vector2(0, 240)
	rows.add_child(_weekly)
	_zone_legend.add_theme_constant_override("h_separation", 18)
	rows.add_child(_zone_legend)
	return _card(rows)


## The best 1, 5 and 20 minutes and the FTP over the period (R65), and the FTP the rides show.
func _progress_card() -> PanelContainer:
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	rows.add_child(UiTheme.caption(tr("Progress")))
	var about: Label = Label.new()
	about.text = tr(
		"Your best 1, 5 and 20 minutes and your FTP week by week (month by month for long periods)."
	)
	about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	about.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(about)
	var legend: HBoxContainer = HBoxContainer.new()
	legend.add_theme_constant_override("separation", 18)
	for entry: Array in _trend_series():
		var key_name: String = entry[1]
		var color: Color = entry[2]
		var dashed: bool = entry[0] == "ftp"
		legend.add_child(ChartKit.legend_key(key_name, color, dashed))
	rows.add_child(legend)
	_trend.custom_minimum_size = Vector2(0, 260)
	rows.add_child(_trend)
	_estimate_row.add_theme_constant_override("separation", 16)
	_estimate_text.add_theme_font_size_override("font_size", 16)
	_estimate_text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_estimate_text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_estimate_row.add_child(_estimate_text)
	UiTheme.main_action(_estimate_button)
	_estimate_button.pressed.connect(_use_estimate)
	_estimate_row.add_child(_estimate_button)
	_estimate_row.hide()
	rows.add_child(_estimate_row)
	return _card(rows)


## The progress chart's series: the key of `OrqwaApp.progress()`, the name and the colour.
static func _trend_series() -> Array[Array]:
	return [
		["one_minute", PowerCurveChart.duration_label(60), ChartKit.crimson()],
		["five_minutes", PowerCurveChart.duration_label(300), ChartKit.amber()],
		["twenty_minutes", PowerCurveChart.duration_label(1200), ChartKit.blue()],
		["ftp", TranslationServer.translate("FTP"), UiTheme.TEXT],
		["test", TranslationServer.translate("FTP test"), UiTheme.MUTED],
	]


static func _card(content: Control) -> PanelContainer:
	var card: PanelContainer = PanelContainer.new()
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.add_child(content)
	return card


func _fill_legend(period_name: String, compare_name: String, with_model: bool) -> void:
	ChartKit.clear(_legend)
	_legend.add_child(ChartKit.legend_key(period_name, ChartKit.blue()))
	if not compare_name.is_empty():
		_legend.add_child(ChartKit.legend_key(compare_name, UiTheme.MUTED))
	if with_model:
		_legend.add_child(ChartKit.legend_key(tr("Model"), ChartKit.amber(), true))


## The model fitted to the period's best efforts (`OrqwaApp.power_model()`) on the curve and in
## words; nothing where it does not fit.
func _show_model(model: Dictionary, per_kg: bool) -> void:
	_model.visible = not model.is_empty()
	if model.is_empty():
		return
	var curve: PackedVector2Array = model["curve"]
	_chart.add_curve(curve, ChartKit.amber(), PackedStringArray(), true)
	var w_prime_kj: float = model["w_prime_kj"]
	_model.text = (
		(
			tr("The model fitted to your best efforts: critical power %s, W′ %.1f kJ.")
			+ " "
			+ tr("Where your curve lies below it, you have probably not gone all out yet.")
		)
		% [_number_text(model["critical_power"], per_kg), w_prime_kj]
	)


## The period's totals (`OrqwaApp.training_overview()`), each with its change from `before`, the
## days just before; without a note if there is nothing to compare with.
func _fill_totals(period: Dictionary, before: Dictionary) -> void:
	ChartKit.clear(_totals)
	# Kept in the row, which it spreads, so the period's choice stays at the right.
	_totals_about.modulate.a = 0.0 if before.is_empty() else 1.0
	if period.is_empty():
		return
	var far: float = KM_PER_MILE * 1000.0 if _imperial else 1000.0
	var high: float = METERS_PER_FOOT if _imperial else 1.0
	var distance: String = "%d mi" if _imperial else "%d km"
	var climbing: String = "%d ft" if _imperial else "%d m"
	# The captions are texts of `WEEKLY`, but for the work.
	var entries: Array[Array] = [
		["Rides", "rides", 1.0, "%d"],
		["Time", "time_s", 3600.0, ""],
		["Distance", "distance_m", far, distance],
		["Climbing", "climbing_m", high, climbing],
		["Training stress", "stress", 1.0, "%d"],
		["Work", "work_kj", 1.0, "%d kJ"],
	]
	for entry: Array in entries:
		var caption: String = entry[0]
		var key: String = entry[1]
		var unit: float = entry[2]
		var format: String = entry[3]
		var total: float = period[key]
		var text: String = _hours(total / unit)
		if not format.is_empty():
			text = format % roundi(total / unit)
		var note: String = ""
		if not before.is_empty():
			var earlier: float = before[key]
			note = _change(total, earlier)
		var cell: VBoxContainer = ChartKit.figure(caption, text, note)
		cell.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_totals.add_child(cell)


## "▲ 12 %" from `earlier` to `now`; "" where nothing was there to grow from.
static func _change(now: float, earlier: float) -> String:
	if earlier <= 0.0:
		return ""
	var percent: int = roundi((now / earlier - 1.0) * 100.0)
	if percent == 0:
		return "= 0 %"
	return "%s %d %%" % ["▲" if percent > 0 else "▼", absi(percent)]


## Easy, moderate and hard riding in one bar with what such a split is called, beside the time
## in each power zone (R412).
func _split_card() -> PanelContainer:
	var grid: ReflowGrid = ReflowGrid.new()
	grid.add_theme_constant_override("h_separation", 40)
	grid.add_theme_constant_override("v_separation", 20)
	var left: VBoxContainer = VBoxContainer.new()
	left.custom_minimum_size = Vector2(380, 0)
	left.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left.add_theme_constant_override("separation", 10)
	left.add_child(UiTheme.caption(tr("Training intensity")))
	_pattern.add_theme_font_size_override("font_size", 22)
	left.add_child(_pattern)
	_pattern_about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_pattern_about.add_theme_color_override("font_color", UiTheme.MUTED)
	left.add_child(_pattern_about)
	left.add_child(_intensity)
	var legend: HFlowContainer = HFlowContainer.new()
	legend.add_theme_constant_override("h_separation", 18)
	# i18n-begin
	for entry: Array in [
		["Easy (Z1–2)", ChartKit.blue()],
		["Moderate (Z3–4)", ChartKit.amber()],
		["Hard (Z5–7)", ChartKit.crimson()],
	]:
		# i18n-end
		var key_name: String = entry[0]
		var color: Color = entry[1]
		legend.add_child(ChartKit.legend_key(key_name, color))
	left.add_child(legend)
	grid.add_child(left)
	var right: VBoxContainer = VBoxContainer.new()
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_theme_constant_override("separation", 10)
	right.add_child(UiTheme.caption(tr("Time in power zones")))
	right.add_child(_zones)
	grid.add_child(right)
	return _card(grid)


func _fill_intensity(overview: Dictionary) -> void:
	var shares: PackedFloat64Array = overview.get("shares", PackedFloat64Array())
	_intensity_card.visible = not shares.is_empty()
	if shares.is_empty():
		return
	var key: String = overview["pattern"]
	var pattern: Array = PATTERNS[key]
	_pattern.text = pattern[0]
	_pattern_about.text = pattern[1]
	_intensity.set_shares(shares, [ChartKit.blue(), ChartKit.amber(), ChartKit.crimson()])
	var seconds: PackedFloat64Array = overview["power_zones"]
	_zones.set_zones(UiTheme.POWER_ZONES, seconds)


## Power per heartbeat on endurance rides, week by week or month by month (R413).
func _heart_card() -> PanelContainer:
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
	return _card(rows)


func _fill_efficiency(progress: Dictionary) -> void:
	var values: PackedFloat64Array = progress.get("efficiency", PackedFloat64Array())
	var known: bool = false
	for value: float in values:
		known = known or value >= 0.0
	_efficiency_card.visible = known
	var starts: PackedInt64Array = progress.get("start_unix_s", PackedInt64Array())
	var monthly: bool = progress.get("monthly", false)
	_efficiency.set_periods(starts, monthly)
	_efficiency.add_series(values, ChartKit.blue(), tr("Efficiency"), false, false)


## The period's best over each key duration, the comparison's under it, below their marks on
## the curve's time axis (R411).
func _fill_figures(current: Array, compared: Array, per_kg: bool) -> void:
	var figures: Array[Array] = []
	for seconds: int in KEY_DURATIONS:
		var other: Dictionary = _effort(compared, seconds)
		var below: String = "" if other.is_empty() else _value_text(other, per_kg)
		figures.append([seconds, _value_text(_effort(current, seconds), per_kg), below])
	_figures.set_figures(figures)


## The profile's shape and what it says, as `OrqwaApp.power_profile()` gives it.
func _fill_profile(profile: Dictionary, period_name: String, per_kg: bool) -> void:
	var spokes: Array[Dictionary] = []
	var complete: bool = true
	var improved: bool = true
	for axis: Dictionary in profile.get("axes", []):
		var duration_s: float = axis["duration_s"]
		var share: float = axis["share"] if axis["share"] != null else -1.0
		var best: float = axis["best_share"] if axis["best_share"] != null else -1.0
		complete = complete and share >= 0.0
		improved = improved and is_equal_approx(share, best)
		(
			spokes
			. append(
				{
					"label": PowerCurveChart.duration_label(duration_s),
					"share": share,
					"best_share": best,
					"value": _number_text(axis["power"], per_kg),
				}
			)
		)
	_radar.set_spokes(spokes)
	ChartKit.clear(_profile_legend)
	_profile_legend.add_child(ChartKit.legend_key(period_name, ChartKit.blue()))
	if not improved:
		_profile_legend.add_child(ChartKit.legend_key(tr("All time"), UiTheme.MUTED))
	_profile_legend.add_child(ChartKit.legend_key(tr("Typical cyclist"), UiTheme.TEXT, true))
	var strongest_s: float = profile.get("strongest_s", 0.0)
	var weakest_s: float = profile.get("weakest_s", 0.0)
	if not complete:
		_profile_about.text = tr("Ride 20 minutes without a pause to complete your profile.")
	elif strongest_s <= 0.0:
		_profile_about.text = tr("You are about as strong over every length.")
	else:
		_profile_about.text = (
			(
				tr("Strongest over %s, weakest over %s.")
				% [
					PowerCurveChart.duration_label(strongest_s),
					PowerCurveChart.duration_label(weakest_s)
				]
			)
			+ " "
			+ tr("A length you never rode all out shows as a weakness.")
		)


## The rides' powers, as `OrqwaApp.ride_powers()` gives them.
func _fill_rides(rides: Array, per_kg: bool) -> void:
	_ride_powers.assign(rides)
	_rides_card.visible = not rides.is_empty()
	_rides.unit = "W/kg" if per_kg else "W"
	_rides.set_rides(_ride_powers)
	if not rides.is_empty():
		_show_ride(rides.size() - 1)


## The figures of ride `index` of those on the chart.
func _show_ride(index: int) -> void:
	var ride: Dictionary = _ride_powers[index]
	var per_kg: bool = _rides.unit == "W/kg"
	var start: int = ride["start_unix_s"]
	var elapsed_s: float = ride["elapsed_s"]
	_ride_title.text = (
		"%s  ·  %s  ·  %s" % [UiTheme.date(start), UiTheme.duration(elapsed_s), ride["name"]]
	)
	var intensity: String = "--"
	if ride["intensity"] != null:
		var share: float = ride["intensity"]
		intensity = "%d %%" % roundi(share * 100.0)
	var stress: String = "--"
	if ride["stress"] != null:
		var tss: float = ride["stress"]
		stress = "%d" % roundi(tss)
	var variability: String = "--"
	if ride["variability"] != null:
		var ratio: float = ride["variability"]
		variability = "%.2f" % ratio
	ChartKit.clear(_ride_figures)
	# i18n-begin
	for figure: Array in [
		["Average power", _number_text(ride["average"], per_kg), ""],
		["Normalized power", _number_text(ride["normalized"], per_kg), ""],
		["Variability", variability, "1.00 is perfectly steady"],
		["Intensity", intensity, "of your FTP then"],
		["Training stress", stress, ""],
	]:
		# i18n-end
		var caption: String = figure[0]
		var value: String = figure[1]
		var note: String = figure[2]
		_ride_figures.add_child(
			ChartKit.figure(caption, value, tr(note) if not note.is_empty() else "")
		)


## Today's fitness, fatigue and form, the last of `loads` (`OrqwaApp.fitness()`), and `ramp`,
## how much fitness changed over the last seven days (R412).
func _fill_today(loads: Dictionary, ramp: float) -> void:
	ChartKit.clear(_today)
	var fitness: PackedFloat64Array = loads.get("fitness", PackedFloat64Array())
	var fatigue: PackedFloat64Array = loads.get("fatigue", PackedFloat64Array())
	var form: PackedFloat64Array = loads.get("form", PackedFloat64Array())
	if form.is_empty():
		return
	var last: int = form.size() - 1
	# i18n-begin
	var figures: Array[Array] = [
		["Fitness", "%d" % roundi(fitness[last]), ""],
		["Fatigue", "%d" % roundi(fatigue[last]), ""],
		["Form", "%+d" % roundi(form[last]), FitnessChart.band(form[last])],
		["Fitness change", "%+.1f" % ramp, "over 7 days"],
	]
	# i18n-end
	for figure: Array in figures:
		var caption: String = figure[0]
		var value: String = figure[1]
		var note: String = figure[2]
		_today.add_child(ChartKit.figure(caption, value, tr(note) if not note.is_empty() else ""))


## The weeks' bars for the metric chosen, from `_weeks`.
func _fill_weekly() -> void:
	var starts: PackedInt64Array = PackedInt64Array()
	var stacks: Array[PackedFloat64Array] = []
	var metric: int = _weekly_metric.selected
	for week: Dictionary in _weeks:
		var start: int = week["start_unix_s"]
		starts.append(start)
		stacks.append(_week_values(week, metric))
	var colors: Array[Color] = [ChartKit.blue()]
	var names: PackedStringArray = PackedStringArray()
	var zones: Array[Array] = []
	if metric == 5:
		zones = UiTheme.POWER_ZONES
	elif metric == 6:
		zones = UiTheme.HEART_RATE_ZONES
	if not zones.is_empty():
		colors.clear()
		for i: int in range(zones.size()):
			var color: Color = zones[i][1]
			colors.append(color)
			names.append("Z%d" % (i + 1))
	_weekly.set_weeks(starts, stacks, colors, names, _week_format(metric))
	_fill_zone_legend(zones)


## One week's values for `metric` (an index of `WEEKLY`): one, or one per zone, in the units
## the bars show (hours, km or mi, m or ft).
func _week_values(week: Dictionary, metric: int) -> PackedFloat64Array:
	var time_s: float = week["time_s"]
	var distance_m: float = week["distance_m"]
	var climbing_m: float = week["climbing_m"]
	var stress: float = week["stress"]
	var rides: int = week["rides"]
	match metric:
		0:
			return PackedFloat64Array([time_s / 3600.0])
		1:
			var km: float = distance_m / 1000.0
			return PackedFloat64Array([km / KM_PER_MILE if _imperial else km])
		2:
			return PackedFloat64Array([climbing_m / METERS_PER_FOOT if _imperial else climbing_m])
		3:
			return PackedFloat64Array([stress])
		4:
			return PackedFloat64Array([float(rides)])
	var seconds: PackedFloat64Array = week["power_zones" if metric == 5 else "heart_rate_zones"]
	var hours: PackedFloat64Array = PackedFloat64Array()
	for value: float in seconds:
		hours.append(value / 3600.0)
	return hours


## How the bars write a value of `metric`.
func _week_format(metric: int) -> Callable:
	match metric:
		1:
			var distance_unit: String = "mi" if _imperial else "km"
			return func(value: float) -> String: return "%d %s" % [roundi(value), distance_unit]
		2:
			var climbing_unit: String = "ft" if _imperial else "m"
			return func(value: float) -> String: return "%d %s" % [roundi(value), climbing_unit]
		3, 4:
			return func(value: float) -> String: return "%d" % roundi(value)
	return func(value: float) -> String: return _hours(value)


## The zones' names in their colours under stacked bars; nothing for totals.
func _fill_zone_legend(zones: Array[Array]) -> void:
	ChartKit.clear(_zone_legend)
	for i: int in range(zones.size()):
		var zone_name: String = zones[i][0]
		var color: Color = zones[i][1]
		_zone_legend.add_child(ChartKit.legend_key("Z%d %s" % [i + 1, tr(zone_name)], color))


## Hours as "4:12 h".
static func _hours(hours: float) -> String:
	var minutes: int = roundi(hours * 60.0)
	return "%d:%02d h" % [minutes / 60, minutes % 60]


## The weeks or months of `progress` (`OrqwaApp.progress()`): the best efforts and the FTP as
## lines, FTP tests as dots.
func _fill_progress(progress: Dictionary, per_kg: bool) -> void:
	_trend.unit = "W/kg" if per_kg else "W"
	var monthly: bool = progress.get("monthly", false)
	var starts: PackedInt64Array = progress.get("start_unix_s", PackedInt64Array())
	_trend.set_periods(starts, monthly)
	for entry: Array in _trend_series():
		var key: String = entry[0]
		var series_name: String = entry[1]
		var color: Color = entry[2]
		var values: PackedFloat64Array = progress.get(key, PackedFloat64Array())
		_trend.add_series(values, color, series_name, key == "ftp", key == "test")


## The FTP the best efforts of the last 90 days show (`OrqwaApp.ftp_estimate()`), next to the
## rider's, with a button to take it; never applied without asking (R65).
func _show_estimate(estimate: Dictionary) -> void:
	_estimate_row.visible = not estimate.is_empty()
	if estimate.is_empty():
		return
	var ftp_w: float = estimate["ftp_w"]
	var current_w: float = _orqwa.profile().get("ftp_w", 0.0)
	var method: String = estimate["method"]
	if method == "critical_power":
		var w_prime_kj: float = estimate["w_prime_kj"]
		_estimate_text.text = (
			tr("Your last 90 days show an FTP of about %d W: critical power, W′ %.1f kJ. Now %d W.")
			% [roundi(ftp_w), w_prime_kj, roundi(current_w)]
		)
	else:
		_estimate_text.text = (
			tr("Your best 20 minutes of the last 90 days show an FTP of about %d W. Now %d W.")
			% [roundi(ftp_w), roundi(current_w)]
		)
	_estimate_button.text = tr("Use %d W") % roundi(ftp_w)
	_estimate_button.visible = roundi(ftp_w) != roundi(current_w)
	_estimate_button.set_meta("watts", ftp_w)


func _use_estimate() -> void:
	var watts: float = _estimate_button.get_meta("watts", 0.0)
	if watts > 0.0 and _orqwa.use_ftp(watts):
		_estimate_text.text = (
			tr("Your FTP is now %d W: zones and workouts follow it.") % roundi(watts)
		)
		_estimate_button.hide()


static func _effort(efforts: Array, seconds: int) -> Dictionary:
	for effort: Dictionary in efforts:
		var duration_s: float = effort["duration_s"]
		if roundi(duration_s) == seconds:
			return effort
	return {}


static func _value_text(effort: Dictionary, per_kg: bool) -> String:
	if effort.is_empty():
		return "--"
	return _number_text(effort["watts_per_kg"] if per_kg else effort["power"], per_kg)


## Power as "312 W" or "4.5 W/kg"; "--" for `null`.
static func _number_text(value: Variant, per_kg: bool) -> String:
	if value == null:
		return "--"
	var number: float = value
	return "%.1f W/kg" % number if per_kg else "%d W" % roundi(number)
