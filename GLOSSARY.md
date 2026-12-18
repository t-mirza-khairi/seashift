# Seashift

Agen AI yang membantu operator open trip bahari menjadwalkan ulang trip saat cuaca buruk atau pelayaran ditutup, dengan keputusan akhir tetap di tangan manusia.

UI memakai istilah Indonesia di bawah ini. Kode memakai padanan Inggris di baris _Kode_, satu-satu dan tidak diganti sinonim.

## Pelaku

**Operator**:
Usaha open trip bahari yang memakai Seashift; satu tenant.
_Kode_: `Operator`
_Avoid_: Organisasi, tenant, klien

**Owner**:
Pengguna Operator yang berwenang menyetujui Kasus; satu-satunya yang bisa mengesahkan Keputusan Trip dan Kebijakan Pembatalan.
_Kode_: `Owner`
_Avoid_: Admin, pemilik akun

**Admin Ops**:
Pengguna Operator yang mengelola Trip dan Peserta serta mengajukan Kasus ke Owner, tanpa wewenang menyetujui.
_Kode_: `AdminOps`
_Avoid_: Staf, operator (huruf kecil)

**Peserta**:
Wisatawan yang terdaftar di sebuah Trip; tidak punya akun dan berinteraksi hanya lewat Tautan Opsi.
_Kode_: `Participant`
_Avoid_: Customer, tamu, user

## Trip dan cuaca

**Trip**:
Satu keberangkatan Kapal dengan tanggal dan Rute tertentu, berisi daftar Peserta.
_Kode_: `Trip`
_Avoid_: Paket, booking, jadwal

**Kapal**:
Armada milik Operator, dengan jenis (dari daftar tetap, misalnya open deck) dan batas tinggi gelombang yang boleh ia hadapi.
_Kode_: `Vessel`
_Avoid_: Armada, perahu

**Destinasi**:
Titik kunjungan dalam sebuah Rute, terletak di tepat satu Perairan.
_Kode_: `Destination`
_Avoid_: Spot, lokasi

**Perairan**:
Wilayah laut sebagaimana dinamai BMKG dalam peringatan gelombangnya, misalnya Perairan Sabang Banda Aceh.
_Kode_: `SeaArea`
_Avoid_: Area, zona laut

**Rute**:
Urutan Destinasi yang didefinisikan Operator. Alih rute selalu berarti berpindah ke Rute lain milik Operator, tidak pernah rute karangan agen.
_Kode_: `Route`
_Avoid_: Itinerary, jalur

**Pemicu**:
Sinyal yang membuka Kasus: Peringatan Gelombang BMKG, Maklumat Pelayaran, atau Simulasi Badai.
_Kode_: `Trigger`

**Maklumat Pelayaran**:
Dokumen KSOP/Syahbandar yang menutup atau membatasi pelayaran, bisa total atau sebagian (Destinasi atau jenis Kapal tertentu). Diunggah Operator dan baru menjadi Pemicu setelah hasil bacaannya dikonfirmasi pengguna.
_Kode_: `SailingNotice`
_Avoid_: Pengumuman KSOP, surat penutupan

**Simulasi Badai**:
Pemicu buatan untuk demo dan uji, diproses persis seperti Pemicu sungguhan.
_Kode_: `StormSimulation`

**Trip Terdampak**:
Trip yang menurut data Pemicu melewati batas Kapal atau termasuk penutupan pelayaran. Kebalikannya "tidak terdampak menurut data", tidak pernah "aman"; keputusan berlayar tetap milik KSOP dan nakhoda.
_Kode_: `affected trip`
_Avoid_: Trip berbahaya, trip aman

## Kasus dan keputusan

**Kasus**:
Satu kejadian Pemicu untuk satu Operator, mencakup semua Trip Terdampak miliknya, dan disetujui Owner sekali sebagai satu paket. Sebuah Trip hanya berada di satu Kasus aktif pada satu waktu.
_Kode_: `Case`
_Avoid_: Insiden, tiket, case per trip

**Perlu Penanganan Manual**:
Status Kasus yang tidak bisa diselesaikan agen atau ditolak Owner dua kali; diserahkan sepenuhnya kepada manusia.
_Kode_: `NeedsManualHandling`

**Opsi Trip**:
Usulan agen untuk satu Trip Terdampak, yaitu tunda, ganti kapal, alih rute, atau batal, beserta Simulasi Kasnya.
_Kode_: `TripOption`

**Keputusan Trip**:
Opsi Trip yang dipilih Owner untuk satu Trip; berlaku untuk seluruh Kapal, bukan per Peserta.
_Kode_: `TripDecision`

**Pilihan Peserta**:
Jawaban Peserta atas Keputusan Trip: ikut, ambil voucher, atau refund.
_Kode_: `ParticipantChoice`

**Tenggat Jawaban**:
Batas waktu Peserta menyampaikan Pilihan Peserta dalam sebuah Kasus.
_Kode_: `ResponseDeadline`

**Pilihan Bawaan**:
Pilihan Peserta yang otomatis berlaku untuk Peserta yang tidak menjawab sebelum Tenggat Jawaban; ditetapkan dalam Kebijakan Pembatalan.
_Kode_: `DefaultChoice`

**Kebijakan Pembatalan**:
Aturan milik Operator yang menentukan nominal refund dan voucher untuk tiap Pilihan Peserta, serta Pilihan Bawaannya.
_Kode_: `CancellationPolicy`
_Avoid_: Policy, syarat refund

## Uang

**Jumlah Dibayar**:
Uang yang sudah disetor seorang Peserta untuk sebuah Trip; dasar perhitungan refund dan voucher.
_Kode_: `amount_paid`
_Avoid_: Harga paket, DP (sebagai dasar hitung)

**Biaya Vendor**:
Pengeluaran Operator untuk sebuah Trip kepada pihak ketiga (dermaga, katering, tiket taman nasional), masing-masing bisa ditarik atau hangus.
_Kode_: `VendorCost`

**Simulasi Kas**:
Perhitungan dampak uang tiap Opsi Trip dalam tiga skenario: semua ikut, semua refund, dan campuran perkiraan.
_Kode_: `CashSimulation`
_Avoid_: Proyeksi, forecast kas

**Kewajiban Refund**:
Catatan uang yang wajib dikembalikan Operator kepada seorang Peserta. Seashift hanya mencatatnya; Owner mentransfer di luar sistem lalu menandainya lunas.
_Kode_: `RefundObligation`
_Avoid_: Refund (sebagai transaksi), pembayaran

**Voucher**:
Catatan hak Peserta atas Trip di kemudian hari senilai tertentu dengan masa berlaku; Seashift mencatatnya tanpa mengelola penukarannya.
_Kode_: `Voucher`

## Komunikasi

**Tautan Opsi**:
Tautan unik tanpa login tempat seorang Peserta melihat Keputusan Trip dan menyampaikan Pilihan Peserta.
_Kode_: `OptionLink`
_Avoid_: Magic link, portal peserta

**Outbox**:
Antrean pesan WhatsApp yang sudah disusun. Setiap pesan dikirim manual oleh pengguna Operator lewat tautan wa.me.
_Kode_: `Outbox`
_Avoid_: Broadcast, WA blast
