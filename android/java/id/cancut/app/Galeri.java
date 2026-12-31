package id.cancut.app;

import android.Manifest;
import android.app.Activity;
import android.content.ContentUris;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Insets;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.provider.MediaStore;
import android.provider.Settings;
import android.util.LruCache;
import android.util.Size;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.widget.BaseAdapter;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.GridView;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Galeri untuk memilih video dan foto. Isinya dibaca dari MediaStore, jadi file aslinya bisa dipakai langsung tanpa
 * disalin, dan urutan ketukan selalu sama dengan urutan di garis waktu.
 *
 * Masukan: "jenis" (media, video, foto) dan "banyak". Hasil: "pilihan" (daftar Uri), atau "lain" = "file" atau "sistem"
 * bila pengguna memilih lewat pemilih milik Android.
 */
public class Galeri extends Activity {
    private static final int IZIN = 1;
    /** Warna mengikuti tema CanCut. */
    private int latar, kotakan, tulisan, redup, aksen, diAksen;

    private static final class Isi {
        long id, lama;
        boolean video;
        String nama;

        Uri uri() {
            return ContentUris.withAppendedId(video ? MediaStore.Video.Media.EXTERNAL_CONTENT_URI : MediaStore.Images.Media.EXTERNAL_CONTENT_URI, id);
        }
    }

    private String jenis;
    private boolean banyak;
    /** Yang ditampilkan: "media", "video", atau "foto". */
    private String saring;
    private List<Isi> semua = new ArrayList<>(), tampil = new ArrayList<>();
    /** Pilihan pengguna menurut urutan ketukan. */
    private final List<Long> pilihan = new ArrayList<>();
    private final ExecutorService kerja = Executors.newFixedThreadPool(4);
    private final LruCache<Long, Bitmap> gambar = new LruCache<Long, Bitmap>((int) Math.min(48 << 20, Runtime.getRuntime().maxMemory() / 8)) {
        @Override
        protected int sizeOf(Long k, Bitmap b) {
            return b.getByteCount();
        }
    };
    private int muatan;
    private long ditanya;
    private boolean pernahDitolak;

    private GridView kisi;
    private LinearLayout tengah, sebagian, saringan;
    private Button tambah;
    private final BaseAdapter daftar = new BaseAdapter() {
        @Override
        public int getCount() {
            return tampil.size();
        }

        @Override
        public Object getItem(int i) {
            return tampil.get(i);
        }

        @Override
        public long getItemId(int i) {
            return tampil.get(i).id;
        }

        @Override
        public View getView(int i, View v, ViewGroup g) {
            Sel s = v == null ? new Sel() : (Sel) v;
            s.pasang(tampil.get(i));
            return s;
        }
    };

    // ---------- Izin ----------

    /** Izin untuk melihat foto dan video. Di Android 14 ke atas pengguna boleh memberi sebagian saja. */
    static String[] izin() {
        if (Build.VERSION.SDK_INT >= 34) {
            return new String[] {Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED};
        }
        return Build.VERSION.SDK_INT >= 33
                ? new String[] {Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_IMAGES}
                : new String[] {Manifest.permission.READ_EXTERNAL_STORAGE};
    }

    static boolean penuh(Activity a) {
        return a.checkSelfPermission(izin()[0]) == PackageManager.PERMISSION_GRANTED;
    }

    /** Boleh melihat galeri, seluruhnya atau sebagian. */
    static boolean boleh(Activity a) {
        return penuh(a) || Build.VERSION.SDK_INT >= 34 && a.checkSelfPermission(Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) == PackageManager.PERMISSION_GRANTED;
    }

    private void minta() {
        ditanya = SystemClock.elapsedRealtime();
        pernahDitolak = shouldShowRequestPermissionRationale(izin()[0]);
        requestPermissions(izin(), IZIN);
    }

    @Override
    public void onRequestPermissionsResult(int kode, String[] p, int[] r) {
        // Dijawab seketika berarti Android tidak menampilkan pertanyaannya lagi: hanya bisa diubah di Setelan.
        boolean buntu = !pernahDitolak && !shouldShowRequestPermissionRationale(izin()[0]) && SystemClock.elapsedRealtime() - ditanya < 500;
        if (r.length > 0 && !boleh(this) && buntu) {
            startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + getPackageName())));
        }
        muat();
    }

    // ---------- Isi galeri ----------

    @Override
    protected void onResume() {
        super.onResume();
        // Izin atau isi galeri bisa berubah selama ditinggal.
        muat();
    }

    @Override
    protected void onDestroy() {
        kerja.shutdownNow();
        super.onDestroy();
    }

    private void muat() {
        int ini = ++muatan;
        if (!boleh(this)) {
            semua = new ArrayList<>();
            susun(true);
            return;
        }
        String jenis = this.jenis;
        new Thread(() -> {
            List<Isi> v = new ArrayList<>();
            String video = String.valueOf(MediaStore.Files.FileColumns.MEDIA_TYPE_VIDEO), foto = String.valueOf(MediaStore.Files.FileColumns.MEDIA_TYPE_IMAGE);
            String[] boleh = jenis.equals("video") ? new String[] {video, video} : jenis.equals("foto") ? new String[] {foto, foto} : new String[] {video, foto};
            String[] kolom = {MediaStore.MediaColumns._ID, MediaStore.Files.FileColumns.MEDIA_TYPE, MediaStore.MediaColumns.DURATION, MediaStore.MediaColumns.DISPLAY_NAME};
            String t = MediaStore.Files.FileColumns.MEDIA_TYPE;
            try (Cursor c = getContentResolver().query(MediaStore.Files.getContentUri("external"), kolom, t + "=? OR " + t + "=?", boleh,
                    MediaStore.MediaColumns.DATE_ADDED + " DESC, " + MediaStore.MediaColumns._ID + " DESC")) {
                while (c != null && c.moveToNext()) {
                    Isi i = new Isi();
                    i.id = c.getLong(0);
                    i.video = c.getInt(1) == MediaStore.Files.FileColumns.MEDIA_TYPE_VIDEO;
                    i.lama = c.getLong(2);
                    i.nama = c.isNull(3) ? "" : c.getString(3);
                    v.add(i);
                }
            } catch (RuntimeException e) {
                // Izin dicabut saat dibaca: tampil kosong, tombol lain tetap bisa dipakai.
            }
            runOnUiThread(() -> {
                if (ini == muatan && !isDestroyed()) {
                    semua = v;
                    List<Long> ada = new ArrayList<>();
                    for (Isi i : v) {
                        ada.add(i.id);
                    }
                    pilihan.retainAll(new java.util.HashSet<>(ada));
                    susun(true);
                }
            });
        }).start();
    }

    /** Sesuaikan layar dengan izin, saringan, dan pilihan. */
    private void susun(boolean isiBerubah) {
        if (isiBerubah) {
            tampil = new ArrayList<>();
            for (Isi i : semua) {
                if (saring.equals("media") || saring.equals("video") == i.video) {
                    tampil.add(i);
                }
            }
        }
        daftar.notifyDataSetChanged();
        boolean boleh = boleh(this);
        kisi.setVisibility(tampil.isEmpty() ? View.GONE : View.VISIBLE);
        tengah.setVisibility(tampil.isEmpty() ? View.VISIBLE : View.GONE);
        sebagian.setVisibility(boleh && !penuh(this) ? View.VISIBLE : View.GONE);
        saringan.setVisibility(boleh && jenis.equals("media") ? View.VISIBLE : View.GONE);
        for (int k = 0; k < saringan.getChildCount(); k++) {
            Button b = (Button) saringan.getChildAt(k);
            boolean on = saring.equals(b.getTag());
            b.setBackground(kotak(on ? aksen : kotakan));
            b.setTextColor(on ? diAksen : tulisan);
            b.setSelected(on);
        }
        if (tampil.isEmpty()) {
            tengah.removeAllViews();
            if (boleh) {
                tengah.addView(teks(penuh(this) ? "Tidak ada yang bisa ditampilkan di sini." : "Belum ada yang diizinkan untuk CanCut.", 15, redup));
            } else {
                tengah.addView(teks("CanCut belum boleh melihat galeri", 17, tulisan));
                tengah.addView(jarak(teks("Dengan izin, video dibaca langsung dari galeri tanpa disalin.", 14, redup), 8));
                tengah.addView(jarak(tombol("Izinkan akses galeri", aksen, diAksen, v -> minta()), 18));
                if (Build.VERSION.SDK_INT >= 33) {
                    tengah.addView(jarak(tombol("Pilih tanpa izin", kotakan, tulisan, v -> lain("sistem")), 10));
                }
            }
        }
        tambah.setVisibility(banyak && boleh ? View.VISIBLE : View.GONE);
        tambah.setEnabled(!pilihan.isEmpty());
        tambah.setAlpha(pilihan.isEmpty() ? 0.4f : 1);
        tambah.setText(pilihan.isEmpty() ? "Tambahkan" : "Tambahkan (" + pilihan.size() + ")");
    }

    private void ketuk(Isi i) {
        if (!pilihan.remove((Long) i.id)) {
            pilihan.add(i.id);
        }
        if (banyak) {
            susun(false);
        } else {
            kirim();
        }
    }

    private void kirim() {
        ArrayList<Uri> v = new ArrayList<>();
        for (long id : pilihan) {
            for (Isi i : semua) {
                if (i.id == id) {
                    v.add(i.uri());
                    break;
                }
            }
        }
        setResult(RESULT_OK, new Intent().putParcelableArrayListExtra("pilihan", v));
        finish();
    }

    private void lain(String ke) {
        setResult(RESULT_OK, new Intent().putExtra("lain", ke));
        finish();
    }

    // ---------- Tampilan ----------

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        jenis = saring = String.valueOf(getIntent().getStringExtra("jenis"));
        banyak = getIntent().getBooleanExtra("banyak", false);
        boolean terang = getIntent().getBooleanExtra("terang", false);
        latar = terang ? 0xFFFBFBFC : 0xFF0E0F12;
        kotakan = terang ? 0xFFECEEF1 : 0xFF1A1B1E;
        tulisan = terang ? 0xFF1B1D20 : 0xFFEDEEF0;
        redup = terang ? 0xFF5C626B : 0xFF9A9EA6;
        aksen = terang ? 0xFF0A7480 : 0xFF2CC6D4;
        diAksen = terang ? 0xFFFFFFFF : 0xFF03191C;
        String[] pilihanAksen = String.valueOf(getIntent().getStringExtra("aksen")).split(" ");
        if (pilihanAksen.length == 2) {
            aksen = (int) Long.parseLong(pilihanAksen[0], 16);
            diAksen = (int) Long.parseLong(pilihanAksen[1], 16);
        }
        // Latar galeri sampai ke balik bilah sistem.
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
        } else {
            getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
        Utama.warnaBilah(this, terang);
        LinearLayout k = new LinearLayout(this);
        k.setOrientation(LinearLayout.VERTICAL);
        k.setBackgroundColor(latar);
        int j = dp(12);
        k.setPadding(j, j, j, j);
        k.setOnApplyWindowInsetsListener((v, i) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                Insets n = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                v.setPadding(j + n.left, j + n.top, j + n.right, j + n.bottom);
            } else {
                v.setPadding(j + i.getSystemWindowInsetLeft(), j + i.getSystemWindowInsetTop(), j + i.getSystemWindowInsetRight(), j + i.getSystemWindowInsetBottom());
            }
            return i;
        });

        LinearLayout atas = new LinearLayout(this);
        atas.setGravity(Gravity.CENTER_VERTICAL);
        TextView judul = teks(jenis.equals("foto") ? "Pilih foto" : jenis.equals("video") ? "Pilih video" : "Pilih video atau foto", 19, tulisan);
        judul.setTypeface(Typeface.DEFAULT_BOLD);
        atas.addView(judul, new LinearLayout.LayoutParams(0, -2, 1));
        atas.addView(tombol("Batal", kotakan, tulisan, v -> finish()), new LinearLayout.LayoutParams(-2, dp(48)));
        k.addView(atas);

        saringan = new LinearLayout(this);
        String[][] s = {{"media", "Semua"}, {"video", "Video"}, {"foto", "Foto"}};
        for (int n = 0; n < s.length; n++) {
            String tag = s[n][0];
            Button t = tombol(s[n][1], kotakan, tulisan, v -> {
                saring = tag;
                susun(true);
                kisi.setSelection(0);
            });
            t.setTag(tag);
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, dp(48), 1);
            p.leftMargin = n == 0 ? 0 : dp(8);
            saringan.addView(t, p);
        }
        k.addView(jarak(saringan, 10));

        sebagian = new LinearLayout(this);
        sebagian.setGravity(Gravity.CENTER_VERTICAL);
        sebagian.addView(teks("CanCut hanya boleh melihat sebagian galeri.", 13, redup), new LinearLayout.LayoutParams(0, -2, 1));
        sebagian.addView(tombol("Ubah", kotakan, tulisan, v -> minta()), new LinearLayout.LayoutParams(-2, dp(48)));
        k.addView(jarak(sebagian, 8));

        FrameLayout isi = new FrameLayout(this);
        kisi = new GridView(this);
        kisi.setNumColumns(GridView.AUTO_FIT);
        kisi.setColumnWidth(dp(104));
        kisi.setStretchMode(GridView.STRETCH_COLUMN_WIDTH);
        kisi.setHorizontalSpacing(dp(3));
        kisi.setVerticalSpacing(dp(3));
        kisi.setAdapter(daftar);
        kisi.setOnItemClickListener((g, v, i, id) -> ketuk(tampil.get(i)));
        isi.addView(kisi, new FrameLayout.LayoutParams(-1, -1));
        tengah = new LinearLayout(this);
        tengah.setOrientation(LinearLayout.VERTICAL);
        tengah.setGravity(Gravity.CENTER);
        tengah.setPadding(dp(16), 0, dp(16), 0);
        tengah.setVisibility(View.GONE);
        isi.addView(tengah, new FrameLayout.LayoutParams(-1, -1));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, 0, 1);
        p.topMargin = dp(10);
        k.addView(isi, p);

        LinearLayout bawah = new LinearLayout(this);
        bawah.addView(tombol("Pilih dari file", kotakan, tulisan, v -> lain("file")), new LinearLayout.LayoutParams(0, dp(50), 1));
        tambah = tombol("Tambahkan", aksen, diAksen, v -> kirim());
        LinearLayout.LayoutParams kanan = new LinearLayout.LayoutParams(0, dp(50), 1);
        kanan.leftMargin = dp(10);
        bawah.addView(tambah, kanan);
        k.addView(jarak(bawah, 10));
        setContentView(k);
        sebagian.setVisibility(View.GONE);
        saringan.setVisibility(View.GONE);
        tambah.setVisibility(View.GONE);
    }

    static String durasi(long ms) {
        long d = Math.round(ms / 1000.0);
        return d >= 3600 ? String.format(Locale.ROOT, "%d:%02d:%02d", d / 3600, d / 60 % 60, d % 60) : String.format(Locale.ROOT, "%d:%02d", d / 60, d % 60);
    }

    /** Satu kotak gambar kecil. */
    private final class Sel extends View {
        private volatile long id = -1;
        private Isi isi;
        private Bitmap b;
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);

        Sel() {
            super(Galeri.this);
        }

        void pasang(Isi i) {
            isi = i;
            int n = pilihan.indexOf(i.id) + 1;
            setContentDescription((i.video ? "Video " + durasi(i.lama) : "Foto") + ", " + i.nama + (n > 0 ? ", dipilih ke-" + n : ""));
            invalidate();
            if (id == i.id && b != null) {
                return;
            }
            id = i.id;
            b = gambar.get(i.id);
            if (b != null) {
                return;
            }
            int s = Math.min(320, Math.max(dp(104), getWidth()));
            kerja.execute(() -> {
                // Kotaknya sudah dipakai gambar lain karena digulir.
                if (id != i.id) {
                    return;
                }
                try {
                    Bitmap g = getContentResolver().loadThumbnail(i.uri(), new Size(s, s), null);
                    runOnUiThread(() -> {
                        gambar.put(i.id, g);
                        if (id == i.id) {
                            b = g;
                            invalidate();
                        }
                    });
                } catch (Exception e) {
                    // File rusak atau sudah dihapus: kotaknya tetap abu-abu.
                }
            });
        }

        @Override
        protected void onMeasure(int w, int h) {
            int n = MeasureSpec.getSize(w);
            setMeasuredDimension(n, n);
        }

        @Override
        protected void onDraw(Canvas c) {
            float w = getWidth();
            c.drawColor(kotakan);
            p.setStyle(Paint.Style.FILL);
            p.setTypeface(Typeface.DEFAULT_BOLD);
            p.setTextSize(12 * getResources().getDisplayMetrics().scaledDensity);
            if (b != null) {
                float k = w / Math.min(b.getWidth(), b.getHeight()), x = (w - b.getWidth() * k) / 2, y = (w - b.getHeight() * k) / 2;
                p.setColor(0xFFFFFFFF);
                c.drawBitmap(b, null, new RectF(x, y, x + b.getWidth() * k, y + b.getHeight() * k), p);
            }
            if (isi.video) {
                String t = durasi(isi.lama);
                float l = p.measureText(t), g = dp(4), tinggi = p.getTextSize() + g;
                p.setColor(0xB0000000);
                c.drawRoundRect(g, w - g - tinggi, g * 3 + l, w - g, g, g, p);
                p.setColor(0xFFFFFFFF);
                p.setTextAlign(Paint.Align.LEFT);
                c.drawText(t, g * 2, w - g * 2, p);
            }
            int n = pilihan.indexOf(isi.id) + 1;
            if (n > 0) {
                p.setColor(aksen & 0x55FFFFFF);
                c.drawRect(0, 0, w, w, p);
                p.setStyle(Paint.Style.STROKE);
                p.setStrokeWidth(dp(3));
                p.setColor(aksen);
                c.drawRect(dp(1), dp(1), w - dp(1), w - dp(1), p);
                p.setStyle(Paint.Style.FILL);
                float r = dp(13), x = w - r - dp(6), y = r + dp(6);
                c.drawCircle(x, y, r, p);
                p.setColor(diAksen);
                p.setTextAlign(Paint.Align.CENTER);
                c.drawText(String.valueOf(n), x, y - (p.ascent() + p.descent()) / 2, p);
            }
        }
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private TextView teks(String s, int ukuran, int warna) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(ukuran);
        t.setTextColor(warna);
        return t;
    }

    private View jarak(View v, int atas) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2);
        p.topMargin = dp(atas);
        v.setLayoutParams(p);
        return v;
    }

    private GradientDrawable kotak(int warna) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(warna);
        g.setCornerRadius(dp(10));
        return g;
    }

    private Button tombol(String s, int warna, int huruf, View.OnClickListener f) {
        Button t = new Button(this);
        t.setText(s);
        t.setAllCaps(false);
        t.setTextColor(huruf);
        t.setBackground(kotak(warna));
        t.setStateListAnimator(null);
        t.setOnClickListener(f);
        return t;
    }
}
