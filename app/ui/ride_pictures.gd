class_name RidePictures
extends HBoxContainer
## A saved ride's pictures (R366, R432) in its summary: the shots of the world and the summary
## card as thumbnails, and a button that saves them to the Downloads folder, named after the ride,
## to add to its post by hand, as platforms take no pictures with an uploaded activity.

## The pictures were saved, or could not be: `text` to show, in `color`.
signal status(text: String, color: Color)

const THUMBNAIL: Vector2 = Vector2(104, 58.5)

var _orqwa: OrqwaApp
var _path: String = ""
var _title: String = ""
var _thumbnails: HBoxContainer = HBoxContainer.new()
var _save: Button = Button.new()


func _init() -> void:
	add_theme_constant_override("separation", 12)
	_thumbnails.add_theme_constant_override("separation", 8)
	add_child(_thumbnails)
	_save.text = tr("Save pictures")
	_save.tooltip_text = tr(
		"Saves the ride's pictures to your Downloads folder, to add to its post"
	)
	_save.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_save.pressed.connect(_on_save)
	add_child(_save)
	hide()


## Shows the pictures of the ride saved at `path`, to be saved as `title`; hidden without any.
func show_ride(orqwa: OrqwaApp, path: String, title: String) -> void:
	_orqwa = orqwa
	_path = path
	_title = title
	for child: Node in _thumbnails.get_children():
		_thumbnails.remove_child(child)
		child.queue_free()
	for picture: String in orqwa.ride_pictures(path):
		var image: Image = Image.load_from_file(picture)
		if image == null or image.is_empty():
			continue
		var thumbnail: TextureRect = TextureRect.new()
		thumbnail.texture = ImageTexture.create_from_image(image)
		thumbnail.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		thumbnail.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		thumbnail.custom_minimum_size = THUMBNAIL
		_thumbnails.add_child(thumbnail)
	visible = _thumbnails.get_child_count() > 0


## Saves as `title` from now on: the rider renamed the ride.
func set_title(title: String) -> void:
	_title = title


func _on_save() -> void:
	var saved: PackedStringArray = _orqwa.export_ride_pictures(
		_path, StravaUploadDialog.downloads_folder(), _title
	)
	if saved.is_empty():
		return
	OS.shell_show_in_file_manager(saved[0])
	status.emit(tr("Pictures saved to your Downloads folder."), UiTheme.SUCCESS_TEXT)
