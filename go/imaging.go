package teamgaga

import (
	"bytes"
	"image"
	"image/color"
	"image/jpeg"
	"image/png"
	"math"
	"strings"

	"golang.org/x/image/webp"
)

// MaxImageBytes is the largest image the platform accepts, and the largest the
// SDK will download or decode.
const MaxImageBytes = 5 * 1024 * 1024

type imageFormat int

const (
	imageFormatJPEG imageFormat = iota
	imageFormatPNG
	imageFormatWebP
)

func (f imageFormat) contentType() string {
	switch f {
	case imageFormatJPEG:
		return "image/jpeg"
	case imageFormatPNG:
		return "image/png"
	default:
		return "image/webp"
	}
}

func (f imageFormat) extension() string {
	switch f {
	case imageFormatJPEG:
		return "jpg"
	case imageFormatPNG:
		return "png"
	default:
		return "webp"
	}
}

var (
	imageJPEGHeader = []byte{0xFF, 0xD8, 0xFF}
	imagePNGHeader  = []byte{0x89, 'P', 'N', 'G', 0x0D, 0x0A, 0x1A, 0x0A}
)

// sniffImageFormat identifies the format from the file header, the same way the
// server does. The file name and any declared content type are ignored.
func sniffImageFormat(data []byte) (imageFormat, bool) {
	switch {
	case bytes.HasPrefix(data, imageJPEGHeader):
		return imageFormatJPEG, true
	case bytes.HasPrefix(data, imagePNGHeader):
		return imageFormatPNG, true
	case len(data) >= 12 && bytes.HasPrefix(data, []byte("RIFF")) && bytes.Equal(data[8:12], []byte("WEBP")):
		return imageFormatWebP, true
	default:
		return 0, false
	}
}

type imageInfo struct {
	format   imageFormat
	width    uint32
	height   uint32
	blurHash string
}

const (
	blurHashSourceSide  = 64
	blurHashComponentsX = 4
	blurHashComponentsY = 3
)

// NewAttachmentFromImageBytes builds an attachment for an image whose bytes you
// already have, such as one you just uploaded with [Images.UploadImage].
//
// url is where the image is hosted. It is not downloaded. The size, MIME type,
// dimensions, and blur hash are computed from data. The file name is the last
// path segment of url, or image.<ext> when the URL has none.
//
// Only JPEG, PNG, and WebP are supported, up to [MaxImageBytes]. This decodes
// the whole image.
func NewAttachmentFromImageBytes(url string, data []byte) (Attachment, error) {
	info, err := inspectImage(data)
	if err != nil {
		return Attachment{}, err
	}
	contentType := info.format.contentType()
	width := info.width
	height := info.height
	blurHash := info.blurHash
	size := uint32(len(data))
	return Attachment{
		Filename:    filenameFor(url, info.format),
		URL:         url,
		Size:        size,
		ContentType: &contentType,
		Width:       &width,
		Height:      &height,
		BlurHash:    &blurHash,
	}, nil
}

func inspectImage(data []byte) (imageInfo, error) {
	if len(data) > MaxImageBytes {
		return imageInfo{}, &ImageError{Kind: ImageErrorTooLarge}
	}
	format, ok := sniffImageFormat(data)
	if !ok {
		return imageInfo{}, &ImageError{Kind: ImageErrorUnsupportedFormat}
	}
	var (
		decoded image.Image
		err     error
	)
	switch format {
	case imageFormatJPEG:
		decoded, err = jpeg.Decode(bytes.NewReader(data))
	case imageFormatPNG:
		decoded, err = png.Decode(bytes.NewReader(data))
	case imageFormatWebP:
		decoded, err = webp.Decode(bytes.NewReader(data))
	}
	if err != nil {
		return imageInfo{}, &ImageError{
			Kind:   ImageErrorDecode,
			Detail: err.Error(),
			Cause:  err,
		}
	}
	width := decoded.Bounds().Dx()
	height := decoded.Bounds().Dy()
	if width <= 0 || height <= 0 {
		return imageInfo{}, &ImageError{
			Kind:   ImageErrorDecode,
			Detail: "the image has no dimensions",
		}
	}
	small, smallWidth, smallHeight := shrinkForBlurHash(decoded, blurHashSourceSide)
	return imageInfo{
		format:   format,
		width:    uint32(width),
		height:   uint32(height),
		blurHash: blurHash(small, smallWidth, smallHeight, blurHashComponentsX, blurHashComponentsY),
	}, nil
}

func filenameFor(url string, format imageFormat) string {
	path := url
	if i := strings.IndexAny(path, "?#"); i >= 0 {
		path = path[:i]
	}
	if i := strings.Index(path, "://"); i >= 0 {
		path = path[i+3:]
	}
	if i := strings.IndexByte(path, '/'); i >= 0 {
		tail := path[i+1:]
		if j := strings.LastIndexByte(tail, '/'); j >= 0 {
			tail = tail[j+1:]
		}
		if tail != "" {
			return tail
		}
	}
	return "image." + format.extension()
}

// shrinkForBlurHash returns tightly packed 8-bit RGB pixels whose longest side
// is at most side. A blur hash keeps only a few low frequencies, so a small
// copy gives the same result far faster.
func shrinkForBlurHash(img image.Image, side int) ([]byte, int, int) {
	bounds := img.Bounds()
	width := bounds.Dx()
	height := bounds.Dy()
	targetWidth, targetHeight := width, height
	if max(width, height) > side {
		if width >= height {
			targetWidth = side
			targetHeight = max(1, int(math.Round(float64(height)*float64(side)/float64(width))))
		} else {
			targetHeight = side
			targetWidth = max(1, int(math.Round(float64(width)*float64(side)/float64(height))))
		}
	}
	rgb := make([]byte, 0, targetWidth*targetHeight*3)
	if targetWidth == width && targetHeight == height {
		for y := range height {
			for x := range width {
				r, g, b := pixelRGB(img, bounds.Min.X+x, bounds.Min.Y+y)
				rgb = append(rgb, r, g, b)
			}
		}
		return rgb, width, height
	}
	for ty := range targetHeight {
		sy := (float64(ty)+0.5)*float64(height)/float64(targetHeight) - 0.5
		if sy < 0 {
			sy = 0
		}
		y0 := int(math.Floor(sy))
		if y0 >= height-1 {
			y0 = height - 1
		}
		y1 := min(y0+1, height-1)
		fy := sy - float64(y0)
		for tx := range targetWidth {
			sx := (float64(tx)+0.5)*float64(width)/float64(targetWidth) - 0.5
			if sx < 0 {
				sx = 0
			}
			x0 := int(math.Floor(sx))
			if x0 >= width-1 {
				x0 = width - 1
			}
			x1 := min(x0+1, width-1)
			fx := sx - float64(x0)
			r00, g00, b00 := pixelRGB(img, bounds.Min.X+x0, bounds.Min.Y+y0)
			r10, g10, b10 := pixelRGB(img, bounds.Min.X+x1, bounds.Min.Y+y0)
			r01, g01, b01 := pixelRGB(img, bounds.Min.X+x0, bounds.Min.Y+y1)
			r11, g11, b11 := pixelRGB(img, bounds.Min.X+x1, bounds.Min.Y+y1)
			r := lerp2D(float64(r00), float64(r10), float64(r01), float64(r11), fx, fy)
			g := lerp2D(float64(g00), float64(g10), float64(g01), float64(g11), fx, fy)
			b := lerp2D(float64(b00), float64(b10), float64(b01), float64(b11), fx, fy)
			rgb = append(rgb, uint8(math.Round(r)), uint8(math.Round(g)), uint8(math.Round(b)))
		}
	}
	return rgb, targetWidth, targetHeight
}

func pixelRGB(img image.Image, x, y int) (uint8, uint8, uint8) {
	// NRGBA conversion discards alpha without premultiplying the colour.
	c := color.NRGBAModel.Convert(img.At(x, y)).(color.NRGBA)
	return c.R, c.G, c.B
}

func lerp2D(v00, v10, v01, v11, fx, fy float64) float64 {
	top := v00 + (v10-v00)*fx
	bottom := v01 + (v11-v01)*fx
	return top + (bottom-top)*fy
}

const blurHashBase83 = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~"

func pushBase83(out *strings.Builder, value uint32, digits int) {
	div := uint32(1)
	for range digits - 1 {
		div *= 83
	}
	for range digits {
		digit := (value / div) % 83
		out.WriteByte(blurHashBase83[digit])
		if div > 1 {
			div /= 83
		}
	}
}

func srgbToLinear(value uint8) float64 {
	v := float64(value) / 255.0
	if v <= 0.04045 {
		return v / 12.92
	}
	return math.Pow((v+0.055)/1.055, 2.4)
}

func linearToSRGB(value float64) uint32 {
	v := min(max(value, 0.0), 1.0)
	if v <= 0.0031308 {
		return uint32(v*12.92*255.0 + 0.5)
	}
	return uint32((1.055*math.Pow(v, 1.0/2.4)-0.055)*255.0 + 0.5)
}

func signPow(value, exp float64) float64 {
	return math.Copysign(math.Pow(math.Abs(value), exp), value)
}

// blurHash encodes tightly packed 8-bit RGB pixels as a blur hash.
// The Rust, Python, and TypeScript SDKs implement the same algorithm and share
// the test vectors.
func blurHash(rgb []byte, width, height, componentsX, componentsY int) string {
	linear := make([]float64, len(rgb))
	for i, v := range rgb {
		linear[i] = srgbToLinear(v)
	}
	factors := make([][3]float64, 0, componentsX*componentsY)
	for j := range componentsY {
		for i := range componentsX {
			normalisation := 2.0
			if i == 0 && j == 0 {
				normalisation = 1.0
			}
			var sum [3]float64
			for y := range height {
				basisY := math.Cos(math.Pi * float64(j) * float64(y) / float64(height))
				for x := range width {
					basis := math.Cos(math.Pi*float64(i)*float64(x)/float64(width)) * basisY
					at := (y*width + x) * 3
					sum[0] += basis * linear[at]
					sum[1] += basis * linear[at+1]
					sum[2] += basis * linear[at+2]
				}
			}
			scale := normalisation / float64(width*height)
			factors = append(factors, [3]float64{
				sum[0] * scale,
				sum[1] * scale,
				sum[2] * scale,
			})
		}
	}

	dc, ac := factors[0], factors[1:]
	var out strings.Builder
	out.Grow(4 + 2*len(factors))
	pushBase83(&out, uint32((componentsX-1)+(componentsY-1)*9), 1)

	maximum := 1.0
	if len(ac) == 0 {
		pushBase83(&out, 0, 1)
	} else {
		actual := 0.0
		for _, factor := range ac {
			for _, value := range factor {
				actual = max(actual, math.Abs(value))
			}
		}
		quantised := int(math.Floor(actual*166.0 - 0.5))
		quantised = min(max(quantised, 0), 82)
		pushBase83(&out, uint32(quantised), 1)
		maximum = float64(quantised+1) / 166.0
	}

	dcValue := (linearToSRGB(dc[0]) << 16) + (linearToSRGB(dc[1]) << 8) + linearToSRGB(dc[2])
	pushBase83(&out, dcValue, 4)

	quantise := func(value float64) uint32 {
		scaled := signPow(value/maximum, 0.5)*9.0 + 9.5
		return uint32(min(max(math.Floor(scaled), 0.0), 18.0))
	}
	for _, factor := range ac {
		value := quantise(factor[0])*19*19 + quantise(factor[1])*19 + quantise(factor[2])
		pushBase83(&out, value, 2)
	}
	return out.String()
}
