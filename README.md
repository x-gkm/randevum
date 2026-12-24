# Randevum — Clinic Management System (v2)

Educational extension of the supplied Randevum source. Original Rust/Warp API,
Yew/WebAssembly frontend, SQLx/PostgreSQL database, Cargo workspace and Nix flake
are preserved. The original source declares MIT in Cargo.toml; retain original
attribution and verify redistribution rights and course rules before submitting.
This is a local academic demonstration, not a validated clinical system. Use
fictional data only; do not use it for clinical decisions or store real health data.

## Windows 11 + WSL Ubuntu installation (Turkish)

### 1. Windows tarafı
PowerShell'i yönetici olarak aç ve henüz WSL yoksa şunu çalıştır:

```powershell
wsl --install -d Ubuntu
```

Gerekirse yeniden başlat. Ubuntu uygulamasını aç ve kullanıcı hesabını tamamla.
PowerShell'de `wsl -l -v` ile Ubuntu'nun WSL 2 olduğunu kontrol et.

### 2. Ubuntu tarafı
Ubuntu terminalinde (PowerShell değil):

```bash
sudo apt update
sudo apt install -y nix-bin git unzip curl
mkdir -p ~/.config/nix
nano ~/.config/nix/nix.conf
```

Dosyada aşağıdaki satır yoksa ekle. Ctrl+O, Enter, Ctrl+X ile kaydet.

```ini
experimental-features = nix-command flakes
```

```bash
sudo systemctl enable --now nix-daemon.socket
nix --version
```

Systemd kapalıysa Ubuntu'da `sudo nano /etc/wsl.conf` aç ve mevcut
ayarları koruyarak `[boot]` bölümüne `systemd=true` ekle.
Windows PowerShell'de `wsl --shutdown` çalıştır, Ubuntu'yu yeniden aç,
daemon komutunu yeniden çalıştır. Nix önceden kuruluysa tekrar kurma.

### 3. ZIP'i çıkar ve proje klasörünü aç
ZIP'in Windows Downloads dizininde bulunduğu ve Windows kullanıcı klasörünün
User olduğu varsayımıyla Ubuntu'da:

```bash
cd ~
unzip /mnt/c/Users/User/Downloads/randevum-clinic-v2.zip
cd ~/randevum-clinic-v2
git init
git add .
nix develop
```

Dosyan farklı bir klasördeyse yolu değiştir. Aynı isimde klasör varsa
üzerine yazmak yerine yedekle. İlk `nix develop` internet bağlantısı gerektirir;
Rust nightly, WASM hedefi, PostgreSQL, Trunk ve diğer araçlar sağlanır.
`git add .` Nix flake'in yeni dosyaları görebilmesi içindir; GitHub'a yüklemez.
VS Code'da Microsoft WSL eklentisi kuruluysa başka bir Ubuntu terminalinde:

```bash
cd ~/randevum-clinic-v2
code .
```

### 4. Üç terminal aç
Tüm terminaller Ubuntu/WSL ortamında olmalı. Her biri açık kalmalı.

**Terminal 1: PostgreSQL (5433)**

```bash
cd ~/randevum-clinic-v2
nix develop
backend-services up
```

PostgreSQL başlatılana kadar bekle. Veri dizini proje altındaki data/ klasörüdür.

**Terminal 2: Rust API (3000)**

```bash
cd ~/randevum-clinic-v2
nix develop
read -rsp 'Yeni yerel admin parolası: ' RANDEVUM_ADMIN_PASSWORD; echo
export RANDEVUM_ADMIN_PASSWORD
TZ=Europe/Istanbul cargo run
```

En az 8 karakterli, benzersiz yerel parola kullan. İlk açılışta SQLx
migration'ları otomatik uygular ve boş kullanıcı tablosuna admin ekler.
İlk kez hesap oluşturulduktan sonra parola ortam değişkeni mevcut parolayı
değiştirmez. Terminalde `listening on http://127.0.0.1:3000` mesajını bekle.
Bu sırada derleme uzun sürebilir.

**Terminal 3: Yew frontend (8080)**

```bash
cd ~/randevum-clinic-v2
nix develop
cd frontend
trunk serve
```

Windows Chrome/Edge'de http://localhost:8080 adresine git.
Kullanıcı adı admin, parola Terminal 2'de belirlediğin paroladır.
Backend yalnızca yerel loopback adresine bağlıdır. Secure cookie localhost'ta
çalışmalıdır; sadece yerel HTTP testinde gerekiyorsa backend'i
`COOKIE_SECURE=false TZ=Europe/Istanbul cargo run` ile başlat. Bu ayarı uzak
veya gerçek ortamda kullanma.

### 5. Örnek veri ve altı rolü dene (yalnızca kurmaca veri)

1. Admin olarak **Users** sayfasında Doctor, Nurse, Receptionist, Accountant,
   Patient rollerinde ayrı hesaplar oluştur; her hesap için kendi test parolanı kullan.
2. **Doctors** sayfasında örnek doktor profili, **Patients** sayfasında örnek hasta
   profili oluştur.
3. **Departments** sayfasında bölüm oluştur ve ID'sini not et.
4. **Account links** sayfasında doktor/hasta profil ID'lerini doğru kullanıcı
   hesabı ID'leriyle eşleştir. Doktoru bölüm ID'si ile bağla. Account ID ile
   profile ID farklıdır. Yanlış kişiye hesap bağlama; link bir kez yapılır.
5. **Appointments** sayfasında örnek randevu oluştur; **Nurse assignments**
   sayfasında randevu ID'sine hemşire hesabını ata.
6. Doktor olarak giriş yap: My appointments > appointment ID; Medical records
   ekranına kurmaca kayıt ekle. Prescriptions ekranında medical record ID ile
   taslak oluştur, çıkan prescription ID ile kurmaca bir test öğesi ekle ve
   aynı ID ile Publish yap. Gerçek ilaç/dosaj kullanma.
7. Hemşire olarak giriş yap: Assigned appointments ve Nursing records üzerinden
   sadece görevlendirildiğin randevuya kurmaca bakım notu ekle.
8. Receptionist olarak hasta ve randevu işlemlerini dene. Users'a erişemez.
9. Accountant olarak Billing appointments ekranından randevu ID'sini al,
   Payments ekranında örnek ödeme kaydet ve sırasıyla paid/refunded durumlarını dene.
   Gerçek para transferi yapılmaz.
10. Patient olarak giriş yap: My appointments, Doctor directory, yayımlanmış
    My prescriptions ve My payments sayfalarını kontrol et. Kendi adına
    gelecek tarihli randevu oluşturabilir/iptal edebilir.
11. Başka bir doktor/hasta hesabıyla giriş yap; önceki hesabın kayıtları
    görünmemelidir. Yetkisiz URL ve API istekleri de engellenmelidir.

### 6. PostgreSQL ve testler

Dördüncü terminalde:

```bash
cd ~/randevum-clinic-v2
nix develop
psql "$DATABASE_URL"
```

```sql
\dt
SELECT unnest(enum_range(NULL::user_role));
SELECT count(*) FROM information_schema.tables
WHERE table_schema='public' AND table_type='BASE TABLE'
AND table_name <> '_sqlx_migrations';
\q
```

Beklenen: altı rol ve 10 uygulama tablosu. SQLx'in kendi migration takip tablosu
ayrıca bulunur ve sayıya dahil edilmez.

PostgreSQL açıkken proje kökünden:

```bash
cargo check --workspace
cargo test --workspace --exclude randevum-frontend
cargo check -p randevum-frontend --target wasm32-unknown-unknown
(cd frontend && trunk build)
python3 scripts/check_structure.py
```

Cargo testleri geçici test veritabanları oluşturur; DATABASE_URL kullanıcısının
veritabanı oluşturma yetkisi olmalıdır. Testler gerçek PostgreSQL gerektirir.
Test komutları gerçek klinik verisine karşı çalıştırılmamalıdır.

### 7. Eski sürümden geçiş ve yeniden başlatma
Bu ZIP yeni bir klasörde temiz kurulum için hazırlanmıştır. Eski klasörün
data/ dizini ZIP'e dahil değildir. Eski veritabanını korumak istiyorsan önce
yedek al; yeni iki migration'ı ve tüm güncellenmiş kaynak dosyalarını eski
proje dizinine uygula (çalışan servisleri durdur). İlk migration değiştirilmedi.
Eski staff rolü otomatik olarak receptionist olur. Eski kullanıcı parolaları
değişmez. Veritabanını silme. Aktarım bu ortamda test edilmedi.

Bilgisayar yeniden başlatılınca 4. adımdaki üç terminali tekrar başlat;
kurulum komutlarını tekrar çalıştırmana gerek yok.

## Database and security design

| Table | Main relation |
|---|---|
| users | user accounts, six enum roles |
| sessions | users 1:N |
| departments | department 1:N doctors |
| doctors | optional unique user ownership, department FK |
| patients | optional unique user ownership |
| appointments | patient FK, doctor FK, optional nurse account FK |
| medical_records | appointment 1:0..1 |
| prescriptions | medical record 1:N |
| prescription_items | prescription 1:N |
| payments | appointment 1:N |

Original appointment overlap constraint, password hashing, session cookies,
login throttling and CSRF header check are preserved. Appointment patient/doctor
ownership is immutable; cancel and rebook instead of reassigning an existing
appointment. The application uses exact role checks and SQL predicates keyed
to the authenticated user's ID, not browser-supplied owner IDs. Doctors and
patients require an admin-created profile/account link; unlinked users see
no own records. Nurses must be explicitly assigned to appointments.

| Role | Access |
|---|---|
| Admin | front-desk features, users, doctors, departments, account links, nursing assignment, billing |
| Receptionist | registration, scheduling, doctor list, department list, nurse assignment |
| Doctor | own schedule, complete own appointments, own medical records and prescriptions |
| Nurse | assigned schedule, limited assigned medical record view and nursing notes |
| Accountant | billing appointment IDs/times and payments, no clinical notes |
| Patient | own schedule, booking/cancellation, published own prescriptions, own payment records |

All original front-desk endpoints are restricted to Admin/Receptionist;
admin-only writes remain admin-only. New routes follow /api/clinic/{module}.
GET modules: departments, links, assignments, schedule, directory, records,
prescriptions, billing-appointments, payments (each role-restricted).
POST actions: departments, department-link, doctor-link, patient-link,
assignments, records, prescriptions, prescription-items, publish, book, cancel,
complete, payments, payment-status. POST bodies are JSON string-key/string-value
objects; unknown actions/unauthorized roles are denied. Ownership failures
return 404; roles without access return 403. Published prescriptions are
read-only, with at least one item required. Payments are bookkeeping records,
not actual payment processing.

## Verification and limitations

See TEST_STATUS.md for the exact checks run and remaining verification.
The project extends the supplied source; runtime and compiler validation are
required before claiming that all features work. The new forms use record IDs
from their respective tables to keep this student demo simple.
No real payment gateway, legal/health compliance certification, audit trail,
production deployment, billing totals, or clinical validation is implemented.
The admin cannot edit clinical records. Existing front-desk notes are intended
for administrative purposes only. Account ownership links are one-time;
correct a mistaken link through a reviewed database maintenance procedure.
