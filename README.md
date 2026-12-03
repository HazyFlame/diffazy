# diffazy

Ứng dụng desktop (Rust + Tauri v2) để **so sánh 2 đoạn text**, tự động nhận dạng và
format **JSON / XML** trước khi so sánh, sắp xếp dữ liệu theo **param** để tránh
lệch dòng gây so sánh sai, và **tô màu** từng khác biệt.

![diffazy](screenshot.png)

## Tính năng

| Nhóm | Chi tiết |
|---|---|
| Tự nhận dạng | JSON, XML hoặc text thường (hoặc ép chế độ bằng dropdown) |
| Format tự động | JSON pretty-print 2 space; XML indent 2 space, tự đóng thẻ rỗng |
| Sắp xếp theo param | Object key sort alphabet; array/XML children sort theo param (`id`, `code`, `name`… hoặc tự dò) |
| So sánh | Diff theo dòng (Myers O(ND)) + diff theo từ ở mức ký tự để chỉ rõ chỗ đổi |
| Màu sắc | 🟩 thêm · 🟥 xoá · 🟨 sửa (highlight đậm đúng đoạn thay đổi) · xám = giống |
| Chế độ xem | Song song (split) hoặc Hợp nhất (unified) |
| Lọc | "Chỉ khác biệt" — ẩn dòng giống, gộp thành `⋯ N dòng giống nhau` |
| Khác | Bỏ qua hoa/thường, bỏ qua khoảng trắng, xem bản đã chuẩn hoá, đổi bên A⇄B, `Ctrl+Enter` |

## Chạy

```bash
cd src-tauri
cargo run                 # chế độ dev
```

## Build ra file .exe

```bash
cd src-tauri
cargo build --release
# -> src-tauri/target/release/diffazy.exe  (double-click để chạy, không cần console)
```

Muốn tạo bộ cài (NSIS):

```bash
cargo install tauri-cli --version "^2"
cd src-tauri
cargo tauri build         # -> target/release/bundle/nsis/*.exe
```

## Test

```bash
cd src-tauri
cargo test --lib          # 13 test: chuẩn hoá JSON/XML, sort theo param, Myers diff, word diff
```

## Cách hoạt động

```
input A ─┐
         ├─► detect (JSON/XML/text) ─► canonicalize ─► lines ─► Myers diff ─► rows + màu
input B ─┘                             │
                                       ├─ JSON: sort key + sort array theo param, pretty 2 space
                                       ├─ XML : sort attribute + sort thẻ con, indent 2 space
                                       └─ text: trim / gộp space / lower-case (tuỳ option)
```

Nhờ bước **chuẩn hoá + sắp xếp**, hai tài liệu chỉ khác thứ tự key hoặc thứ tự
phần tử trong array sẽ được coi là **giống nhau**, còn khác biệt thật thì vẫn hiện
đúng dòng, đúng vị trí.

## Cấu trúc

```
diffazy/
├── .gitignore                # bỏ qua target/, gen/schemas
├── logo.png                  # logo gốc (nguồn sinh icon)
├── dist/                     # frontend tĩnh (không cần bundler)
│   ├── index.html
│   ├── app.css
│   ├── app.js                # UI + engine JS dự phòng khi mở bằng browser
│   └── logo.png              # logo hiển thị trên header
├── src-tauri/
│   ├── src/
│   │   ├── canon.rs          # detect + format + sort JSON/XML
│   │   ├── diff.rs           # Myers diff + word diff
│   │   ├── lib.rs            # command `compare`, dựng rows/stats
│   │   └── main.rs
│   ├── tauri.conf.json
│   └── icons/
└── tools/gen_icons.py        # sinh icon .ico/.png từ logo.png
```

## Ghi chú khi sửa frontend

Asset của `dist/` được nhúng vào binary lúc compile. `build.rs` đã khai báo
`rerun-if-changed` cho từng file nên sửa `dist/*` rồi `cargo build --release` là đủ.
Nếu thấy giao diện như "không đổi" (do cache codegen của Tauri), chạy:

```bash
cd src-tauri
cargo clean -p diffazy && cargo build --release
```

Muốn dev nhanh có hot-reload thì cài Tauri CLI và dùng `cargo tauri dev`
(khi đó frontend được nạp từ thư mục, không nhúng vào binary).

## Logo & icon

`logo.png` (badge vuông trên nền tối, có glow) là nguồn duy nhất. Sinh lại bộ icon:

```bash
python tools/gen_icons.py     # cần Pillow + numpy: pip install pillow numpy
```

Script tự dò bbox badge theo ngưỡng sáng nên **đổi logo chỉ cần chạy lại**, không phải
sửa toạ độ. Nó cắt badge, bỏ nền đen + glow, bo góc thành trong suốt, rồi xuất
`src-tauri/icons/{16,24,32,48,64,128,256,512}.png` + `icon.ico` + `dist/logo.png`.
Với 16/24/32 px, script vẽ lại badge (gradient lấy từ logo) và phóng to phần nội dung
(2 trang tài liệu + mũi tên) để icon không bị nhoè.

## Ghi chú kỹ thuật

- Frontend gọi backend qua `invoke('compare', …)`; nếu mở `dist/index.html` trực
  tiếp bằng browser thì tự chuyển sang engine JS (cùng thuật toán) để vẫn dùng được.
- Với dữ liệu rất lớn (trên ~12.000 dòng), thuật toán tự hạ cấp sang so sánh khối
  để giữ tốc độ.
