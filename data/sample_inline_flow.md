# Test InlineFlow & Side-by-Side Images

## 1. Hai ảnh song song (`<p align="center">` + `width="49%"`)

<p align="center">
  <img src="images/Screenshot_20260920_141409.png" width="49%" alt="Screenshot 1" />
  <img src="images/Screenshot_20260920_141428.png" width="49%" alt="Screenshot 2" />
</p>

## 2. Hai ảnh có text xen giữa trong `<p align="center">`

<p align="center">
  <img src="images/Screenshot_20260920_141409.png" width="240" alt="Before" />
  <strong> vs </strong>
  <img src="images/Screenshot_20260920_141428.png" width="240" alt="After" />
</p>

## 3. Markdown inline thuần (ảnh + text cùng dòng)

Xem trước giao diện: ![Left](images/Screenshot_20260920_141409.png) **so sánh với** ![Right](images/Screenshot_20260920_141428.png) trên cùng một đoạn.

## 4. Ảnh đơn đứng riêng (vẫn giữ `Block::Image`)

![Single Screenshot](images/Screenshot_20260920_141409.png)
