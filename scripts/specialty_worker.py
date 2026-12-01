"""Local photo and CAD worker for Convertine's bounded process adapter."""
import argparse
from contextlib import ExitStack
import os
from pathlib import Path
import sys
import warnings


PHOTO_FORMATS = {
    "png": "PNG", "jpg": "JPEG", "tiff": "TIFF", "webp": "WEBP",
    "avif": "AVIF", "bmp": "BMP", "psd": "PSD", "heic": "HEIF", "tga": "TGA",
}


def convert_photo(args):
    from PIL import Image, ImageOps

    def check_size(width, height):
        if width < 1 or height < 1 or width * height > args.max_pixels:
            raise ValueError("Photo exceeds the decoded pixel budget")

    Image.MAX_IMAGE_PIXELS = args.max_pixels
    warnings.simplefilter("error", Image.DecompressionBombWarning)
    if args.source_format == "raw":
        import rawpy

        with rawpy.imread(str(args.source)) as raw:
            check_size(raw.sizes.raw_width, raw.sizes.raw_height)
            photo = Image.fromarray(raw.postprocess(
                use_camera_wb=True, output_color=rawpy.ColorSpace.sRGB, output_bps=8,
            ))
    else:
        with ExitStack() as decoder:
            if args.source_format == "heic":
                if args.heic_path is not None:
                    sys.path.insert(0, str(args.heic_path))
                    # The verified wheel is unpacked as-is. pip normally moves these DLLs.
                    for directory in args.heic_path.glob("pillow_heif-*.data/platlib"):
                        decoder.enter_context(os.add_dll_directory(str(directory)))
                from pillow_heif import register_heif_opener
                register_heif_opener()
            with Image.open(args.source, formats=[PHOTO_FORMATS[args.source_format]]) as original:
                check_size(*original.size)
                if args.source_format != "psd" and getattr(original, "n_frames", 1) != 1:
                    raise ValueError("Photo conversion supports one image per file")
                photo = ImageOps.exif_transpose(original)
    check_size(*photo.size)
    target = PHOTO_FORMATS[args.target_format]
    icc = photo.info.get("icc_profile")
    exif = photo.getexif()
    if photo.mode == "CMYK":
        if icc:
            from io import BytesIO
            from PIL import ImageCms
            srgb = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB"))
            photo = ImageCms.profileToProfile(
                photo, ImageCms.ImageCmsProfile(BytesIO(icc)), srgb, outputMode="RGB",
            )
            icc = srgb.tobytes()
        else:
            photo = photo.convert("RGB")
    elif photo.mode.startswith("I;16"):
        photo = photo.point(lambda value: value * (1 / 257)).convert("L")
    elif photo.mode not in {"L", "LA", "RGB", "RGBA"}:
        photo = photo.convert("RGBA")
    if "transparency" in photo.info and "A" not in photo.getbands():
        photo = photo.convert("RGBA")

    if target in {"JPEG", "BMP"} and (
        "A" in photo.getbands() or "transparency" in photo.info
    ):
        rgba = photo.convert("RGBA")
        background = Image.new("RGB", photo.size, "white")
        background.paste(rgba, mask=rgba.getchannel("A"))
        photo = background
    if target in {"JPEG", "BMP"} and photo.mode not in {"RGB", "L"}:
        photo = photo.convert("RGB")

    # Encoders may also read inherited metadata from image.info.
    photo.info.clear()
    options = {"quality": args.quality} if target in {"JPEG", "WEBP", "AVIF"} else {}
    if args.keep_metadata and target != "BMP":
        if icc:
            options["icc_profile"] = icc
        if exif:
            options["exif"] = exif.tobytes()
    photo.save(args.output, format=target, **options)
    with Image.open(args.output, formats=[target]) as output:
        output.load()
        if output.size != photo.size or getattr(output, "n_frames", 1) != 1:
            raise ValueError("Photo output verification failed")


def convert_cad(args):
    import ezdxf

    document = ezdxf.readfile(args.source)
    if args.target_format == "dxf":
        return

    from ezdxf.addons.drawing import Frontend, RenderContext
    from ezdxf.addons.drawing.config import BackgroundPolicy, Configuration, ImagePolicy
    from ezdxf.addons.drawing.matplotlib import MatplotlibBackend
    from matplotlib.backends.backend_pdf import PdfPages
    from matplotlib.figure import Figure
    from matplotlib.backends.backend_agg import FigureCanvasAgg

    def local_entity(entity):
        return entity.dxftype() not in {
            "IMAGE", "WIPEOUT", "PDFUNDERLAY", "DWFUNDERLAY", "DGNUNDERLAY", "OLE2FRAME",
        }

    def has_content(layout):
        return any(local_entity(entity) and (
            entity.dxftype() != "VIEWPORT" or entity.dxf.id > 1
        ) for entity in layout)

    sheets = [layout for layout in document.layouts if not layout.is_modelspace and has_content(layout)]
    if not sheets and has_content(document.modelspace()):
        sheets = [document.modelspace()]
    if not sheets or len(sheets) > 250:
        raise ValueError("CAD requires 1–250 non-empty sheets or a non-empty model space")

    context = RenderContext(document)
    config = Configuration(
        background_policy=BackgroundPolicy.WHITE, image_policy=ImagePolicy.IGNORE,
    )
    with PdfPages(args.output) as pdf:
        for sheet in sheets:
            figure = Figure(figsize=(11.69, 8.27), facecolor="white", dpi=96)
            FigureCanvasAgg(figure)
            axes = figure.add_axes((0.035, 0.035, 0.93, 0.93))
            Frontend(context, MatplotlibBackend(axes), config).draw_layout(sheet, filter_func=local_entity)
            if not axes.has_data():
                raise ValueError(f"No supported visible graphics on CAD sheet {sheet.name}")
            axes.margins(0.02)
            pdf.savefig(figure)
            figure.clear()
        if pdf.get_pagecount() != len(sheets):
            raise ValueError("CAD PDF page count verification failed")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["photo", "cad"])
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("source_format")
    parser.add_argument("target_format")
    parser.add_argument("quality", type=int)
    parser.add_argument("metadata", choices=["true", "false"])
    parser.add_argument("max_pixels", type=int)
    parser.add_argument("--heic-path", type=Path)
    args = parser.parse_args()
    args.keep_metadata = args.metadata == "true"
    if args.mode == "photo":
        convert_photo(args)
    else:
        convert_cad(args)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(str(error), file=sys.stderr)
        sys.exit(1)
