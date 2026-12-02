---
# DESIGN.md của archi-tts: skill dm-web đọc file này trước khi làm UI. Lệch với thư viện thì file này thắng, trừ quy tắc [cố định].
version: 1
name: "archi-tts: trang thử giọng đọc"
mode: direct
system: saas
platform: [web-desktop, web-mobile]
personality: precise
colors:
  bg: "#1d2b64"        # chàm (nền tối)
  panel: "#121a40"     # chàm đậm
  fg: "#f4f6fb"        # vải mộc
  muted: "#8fa3e0"     # chàm nhạt, chữ phụ trên nền chàm
  accent: "#e0a73a"    # nghệ: nút chính, thứ đang phát
  danger: "#f87171"    # chỉ lỗi, xoá
  warn: "#f08a3c"      # chờ lượt, đang nạp model (cam, khác hẳn nghệ, luôn kèm icon đồng hồ)
  ok: "#4ade80"
typography:
  family: "Space Grotesk, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
  scale: [12, 14, 16, 19, 22]
spacing: [4, 8, 12, 16, 24, 32]
radius: [5, 8, 14]
motion: "CSS thuần trong web_static/index.html; easing enter cubic-bezier(.2,.8,.2,1)"
---

# archi-tts: thiết kế

## Hướng đi
- Thương hiệu Archi AI Labs "Nhuộm chàm": vải nhuộm chàm + hoa văn mắt trám dựng bằng ô vuông (pixel). File ở `brand/`, sinh bằng `python3 brand/build.py`.
- Cảm giác: công cụ làm việc, gọn, chính xác. Điểm nhấn duy nhất là ô văn bản to như trang kịch bản.
- Chữ ký chuyển động: bấm phát một bản đọc thì 3 vòng sóng lan từ nút phát.
- Bố cục C: một cột giữa rộng tối đa 760 px. Trang kịch bản ở trên: chọn giọng bằng menu bật lên có tìm (không dấu cũng khớp), lọc Clone / Nữ / Nam, nghe mẫu. Bên dưới là 3 tab Bản đã đọc / Kịch bản / Dùng với Claude.
- Mỗi giọng có avatar tròn: chân dung nửa người vẽ pixel trên lưới 20×20, sinh từ id giọng nên mỗi giọng luôn là cùng một người. Tóc và trang phục theo giới tính (nữ có áo dài cổ đứng, nam có sơ mi cà vạt…); có thể đeo kính, có râu, khuyên tai. Giọng clone đeo tai nghe màu nghệ, chỉ chúng được dùng màu này trong avatar.
- Logo trong trang do `brand/build.py` ghi vào thẻ `<template id="brand-icon">` của `web_static/index.html`.
- Nền trang: gradient nhẹ, đậm dần về góc trên trái (chàm đậm #172256) và sáng hơn ở góc dưới phải (#2c3d86); bản sáng là vải mộc với quầng #e3e9f8. Trên đó có đúng một mắt trám lớn, hai vòng nét bậc thang, lệch góc dưới phải như dấu chìm (độ mờ 0,14 tối / 0,1 sáng), mờ dần về phía giữa trang. Hiện dần một lần rồi nhích lên xuống 10 px trong 24 giây; giảm chuyển động thì đứng yên.
- Ô gõ câu có nền và viền riêng, nhãn "Câu cần đọc" hiện rõ.

## Quyết định
| Ngày | Quyết định | Vì sao |
|---|---|---|
| 2026-12-02 | Nhận diện Archi AI Labs: hướng "Nhuộm chàm", bảng màu chàm gốc | Người dùng chọn sau khi xem 3 hướng và 12 tổ hợp màu |
| 2026-12-02 | Logo pixel lưới 24×24 (ô 2,25 trong khung 64), chữ "archi labs" cùng cỡ ô, nét hai ô | Người dùng xem 18 / 24 / 30 / 36 ô cạnh nhau và chọn 24 |
| 2026-12-02 | Nền trang có hoạ tiết nhạt (dải mắt trám từ dưới lên) | Người dùng muốn "thêm background", rồi thấy "hơi đậm": giảm còn khoảng một nửa |
| 2026-12-02 | Bố cục C: một cột, menu chọn giọng, tab ở dưới | Người dùng chọn sau khi xem mock A / B / C |
| 2026-12-02 | Avatar tròn là chân dung nửa người pixel, mỗi giọng một người | Người dùng: "có thể vẽ icon hình tròn cho từng giọng không", rồi "vẽ giống mặt người khác nhau", "kiểu avatar nửa người" (bỏ bản hoạ tiết mắt trám) |
| 2026-12-02 | Nền đổi từ logo lặp sang lưới mắt trám chỉ có nét viền | Người dùng: "nhìn background rối quá" |
| 2026-12-02 | Ô gõ câu có viền và nền riêng | Người dùng: "không nhìn rõ được ô input" (bản trước để ô trong suốt như trang giấy) |
| 2026-12-02 | Bỏ hoạ tiết lặp, để nền trơn | Người dùng xem lưới mắt trám mảnh vẫn thấy: "vẫn dày không nên để background thế này" |
| 2026-12-02 | Nền thêm gradient chàm, sáng quanh mắt trám | Người dùng: "không để kiểu gradient à" |
| 2026-12-02 | Nền: một mắt trám lớn ở góc dưới phải (phương án A) | Người dùng chọn A trong 3 phương án nền nhẹ (A góc, B mũi chỉ thưa, C viền gấu). Mock: `design-review/2026-12-02-background-light.html`. Thay thế các quyết định nền ở trên |
| 2026-12-02 | README mở đầu bằng banner (ảnh JPEG dựng từ Remotion, `video/src/Banner.tsx`: logo, câu giới thiệu, 15 avatar giọng có sẵn), dải badge nền chàm và bảng 4 con số | Người dùng: "thêm mấy badge + con số tổng quát và highlight nó lên", "cần thì làm một cái banner". Banner là ảnh vì GitHub không nạp font trong SVG; con số để dạng chữ (bảng HTML) cho đọc được và tìm được |
| 2026-12-02 | Video: thanh bước là ô số màu nghệ, tên bước, một thanh chia 3 đoạn nối bằng mắt trám; số và tên cuộn lên khi sang bước | Người dùng: "thanh process nhìn vẫn chưa đặc sắc lắm, nhìn cho chuyên nghiệp hơn" (bản cũ: 3 cột chấm tròn, chữ và vạch mảnh) |
| 2026-12-02 | Lời đọc giữ nguyên chữ "Claude", không phiên âm | Người dùng nghe 7 bản ("Clốt", "Cờ-lốt", "Cờ-lót", "Clô", "Cờ-lâu-đơ", "Cờ-lau", "Claude") và chọn bản viết nguyên |
| 2026-12-02 | Trang thử giọng: footer rộng hết trang. Trái: logo và tên Archi AI Labs, một câu giới thiệu, nút "Tặng sao". Phải: 2 cột ngắn (archi-tts: mã nguồn, hướng dẫn, báo lỗi; Archi AI Labs: website, GitHub, plugin khác), tiêu đề cột chữ mờ, link chữ thường không khung. Dưới cùng: bản quyền. Thanh đầu trang có nút GitHub | Người dùng gửi ảnh mẫu footer nhiều cột: "Footer phải rộng và như thế này", rồi bớt cột: "không cần nhiều menu nhỏ thế kia, thừa giấy vẽ voi". Thay bản thẻ nhỏ trong cột 760 px (người dùng: "Ai bảo bạn thiết kế footer như thế") |

## Không bao giờ
- Đỏ làm màu thương hiệu trên giao diện; nghệ không dùng cho trạng thái chờ.
- Hoạ tiết lặp làm nền trang (cả logo lẫn lưới mảnh đều đã bị chê rối, dày).
- Ô nhập không viền, không nền.

## Chưa rõ
- Space Grotesk tải từ Google Fonts; máy không có mạng thì về font hệ thống.
