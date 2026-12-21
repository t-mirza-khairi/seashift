<!--
  AnimatedShip.svelte
  Menampilkan animasi kapal cepat yang:
  1. Mulai berlayar dari ujung pulau di kiri lalu bergerak lurus dari kiri ke kanan (tanpa zoom in/out).
  2. Berhenti permanen saat tiba di posisi kanan (hanya berulang jika halaman di-refresh).
  3. Terus bergoyang halus naik-turun dan oleng karena terkena ombak laut.
-->
<div
  class="pointer-events-none absolute inset-0 overflow-hidden"
  aria-hidden="true"
>
  <!--
    Posisi akhir (tempat kapal berhenti di sisi kanan area laut).
    Ubah nilai `right` atau `bottom` di bawah jika ingin menggeser titik berhenti kapal.
  -->
  <div
    class="absolute right-[4%] bottom-[14%] w-[86%] max-w-[660px] sm:right-[4%] sm:bottom-[15%] sm:w-[68%] lg:right-[4%] lg:bottom-[17%] lg:w-[50%]"
  >
    <!-- Lapisan 1: Gerak lurus dari kiri ke kanan sekali jalan, lalu berhenti (forwards) -->
    <div class="kapal-berlayar">
      <!-- Lapisan 2: Goyangan kapal terkena ombak (berjalan terus-menerus) -->
      <div class="kapal-ombak relative">
        <!-- Jejak buih putih di belakang buritan (sisi kiri kapal), perlahan mereda saat berhenti -->
        <svg
          class="buih-belakang pointer-events-none absolute -left-[34%] bottom-[3%] w-[74%]"
          viewBox="0 0 520 120"
          fill="none"
          xmlns="http://www.w3.org/2000/svg"
        >
          <defs>
            <linearGradient id="wakeLeftFade" x1="1" y1="0.5" x2="0" y2="0.5">
              <stop offset="0%" stop-color="#F2FAFC" stop-opacity="0.72" />
              <stop offset="45%" stop-color="#CBE7EE" stop-opacity="0.32" />
              <stop offset="100%" stop-color="#CBE7EE" stop-opacity="0" />
            </linearGradient>
          </defs>
          <path
            d="M500 72 C390 66 260 54 35 20 C135 58 295 88 490 96 Z"
            fill="url(#wakeLeftFade)"
          />
          <path
            d="M495 82 C370 84 240 72 80 44"
            stroke="rgba(244, 252, 255, 0.55)"
            stroke-width="3"
            stroke-linecap="round"
            stroke-dasharray="18 10"
          />
        </svg>

        <!-- Bayangan lembut permukaan air di bawah lambung kapal -->
        <div
          class="absolute inset-x-[6%] -bottom-[3%] h-[14%] rounded-full bg-[#061824]/65 blur-md"
        ></div>

        <!-- Riak buih halus di sepanjang garis air lambung (tetap hidup terkena ombak) -->
        <div
          class="buih-lambung absolute right-[5%] bottom-[1%] left-[5%] h-[9%] rounded-full bg-gradient-to-r from-[#E6F7FA]/45 via-[#FFFFFF]/65 to-[#E6F7FA]/45 blur-[4px]"
        ></div>

        <!-- Gambar kapal cepat menghadap kanan (tanpa latar belakang) -->
        <img
          src="/images/kapal-cepat.png"
          alt=""
          width="1097"
          height="523"
          fetchpriority="high"
          decoding="async"
          class="relative z-10 h-auto w-full select-none drop-shadow-[0_14px_20px_rgba(6,22,34,0.45)]"
        />
      </div>
    </div>
  </div>
</div>

<style>
  /*
    Animasi 1: Kapal melaju dari ujung pulau di kiri menuju kanan (tanpa zoom / scale).
    - `7s`       : lama perjalanan kapal sampai berhenti (ubah angka ini jika ingin lebih cepat/lambat).
    - `1`        : hanya jalan 1 kali setiap halaman dibuka atau di-refresh.
    - `forwards` : mempertahankan posisi akhir di kanan agar tidak kembali ke kiri.
  */
  .kapal-berlayar {
    will-change: transform;
    animation: kapalDariKiriKeKanan 7s cubic-bezier(0.22, 0.61, 0.36, 1) 1 forwards;
  }

  /*
    Animasi 2: Kapal bergoyang naik-turun dan sedikit oleng karena ombak.
    Berjalan terus-menerus (`infinite`) bahkan setelah kapal berhenti di kanan.
  */
  .kapal-ombak {
    transform-origin: center 78%;
    will-change: transform;
    animation: goyangTerkenaOmbak 4.2s ease-in-out infinite;
  }

  /* Buih belakang kapal terlihat jelas saat melaju, lalu menenang saat kapal berhenti */
  .buih-belakang {
    animation: buihMereda 7.5s ease-out 1 forwards;
  }

  /* Riak air di lambung kapal tetap berdenyut pelan mengikuti ombak */
  .buih-lambung {
    animation: riakLambung 3s ease-in-out infinite;
  }

  @keyframes kapalDariKiriKeKanan {
    from {
      /* Mulai dari sisi kiri (ujung pulau) dengan ukuran normal (tanpa zoom) */
      transform: translateX(-46vw);
    }
    to {
      /* Berhenti tepat di posisi kanan dan tetap di sini sampai halaman di-refresh */
      transform: translateX(0);
    }
  }

  @keyframes goyangTerkenaOmbak {
    0% {
      transform: translateY(0px) rotate(-1.2deg);
    }
    25% {
      transform: translateY(-7px) rotate(1.1deg);
    }
    50% {
      transform: translateY(2px) rotate(1.5deg);
    }
    75% {
      transform: translateY(-5px) rotate(-1.4deg);
    }
    100% {
      transform: translateY(0px) rotate(-1.2deg);
    }
  }

  @keyframes buihMereda {
    0% {
      opacity: 0.95;
      transform: scaleX(1.06);
    }
    75% {
      opacity: 0.8;
      transform: scaleX(1);
    }
    100% {
      opacity: 0.25;
      transform: scaleX(0.72);
    }
  }

  @keyframes riakLambung {
    0%,
    100% {
      opacity: 0.65;
      transform: scaleX(0.96);
    }
    50% {
      opacity: 0.95;
      transform: scaleX(1.04);
    }
  }

  /* Jika pengguna mengaktifkan mode hemat gerak, kapal langsung diam di posisi akhir */
  @media (prefers-reduced-motion: reduce) {
    .kapal-berlayar,
    .kapal-ombak,
    .buih-belakang,
    .buih-lambung {
      animation: none;
      transform: none;
    }
  }
</style>
