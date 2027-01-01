class_name StravaPictures
extends AcceptDialog
# gdlint: disable=max-line-length
## Adding a ride's pictures on Strava (R432). Strava takes none from other apps, so once the ride
## is there its page opens to be edited, with the pictures' folder beside it to drag them from.

const STRAVA: String = "strava"

## The rides whose pictures are to be added once Strava has them, by path: their title.
static var _expected: Dictionary[String, String] = {}

var _orqwa: OrqwaApp
var _busy: Callable
var _page: String = ""
var _picture: String = ""


## The ride at `path`, on its way to Strava, gets its pictures added there as `title`, unless it
## has none.
static func expect(orqwa: OrqwaApp, path: String, title: String) -> void:
	if not orqwa.ride_pictures(path).is_empty():
		_expected[path] = title


## Follows `orqwa`'s uploads. While `busy` says so, as during a ride, no page is opened, nor if the
## rider turned that off.
func bind(orqwa: OrqwaApp, busy: Callable) -> void:
	_orqwa = orqwa
	_busy = busy
	_orqwa.upload_finished.connect(_on_upload_finished)


func _ready() -> void:
	theme = UiTheme.build()
	title = tr("Add the pictures on Strava")
	ok_button_text = tr("Done")
	# It comes up by itself: it must not get in the way of another dialog.
	exclusive = false
	var steps: Label = Label.new()
	steps.text = tr(
		"Your ride is on Strava, and its page is open in your browser. Strava takes no pictures from other apps, so add them there:\n\n1. Drag the ride's pictures from the folder that opened onto Media.\n2. Press Save."
	)
	steps.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	steps.custom_minimum_size = Vector2(520, 170)
	add_child(steps)
	add_button(tr("Open Strava again"), false, "strava")
	add_button(tr("Show the pictures"), false, "folder")
	custom_action.connect(
		func(action: StringName) -> void:
			if action == &"strava":
				OS.shell_open(_page)
			else:
				OS.shell_show_in_file_manager(_picture)
	)


func _on_upload_finished(path: String, platform: String, url: String) -> void:
	if platform != STRAVA or not _expected.has(path):
		return
	var ride_title: String = _expected[path]
	_expected.erase(path)
	if _busy.call() or not _orqwa.after_ride()["strava"]:
		return
	var saved: PackedStringArray = _orqwa.export_ride_pictures(
		path, StravaUploadDialog.downloads_folder(), ride_title
	)
	if saved.is_empty():
		return
	_page = url + "/edit"
	_picture = saved[0]
	OS.shell_show_in_file_manager(_picture)
	OS.shell_open(_page)
	popup_centered()
