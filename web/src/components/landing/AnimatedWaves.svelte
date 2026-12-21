<!--
  AnimatedWaves.svelte
  Menampilkan beberapa lapis ombak laut yang bergerak halus ke kiri dan kanan.
  Properti `layer` mengatur posisi ombak:
  - "back"  : ombak tipis di belakang kapal (dekat cakrawala)
  - "front" : ombak lebih jelas di depan lambung kapal & bagian bawah layar
-->
<script lang="ts">
  let {
    layer = "front",
  }: {
    layer?: "back" | "front";
  } = $props();
</script>

{#if layer === "back"}
  <!-- Lapisan ombak belakang (riakan air laut jauh & kilau senja) -->
  <div
    class="pointer-events-none absolute inset-x-0 top-[42%] bottom-[22%] overflow-hidden"
    aria-hidden="true"
  >
    <div class="wave-track wave-slow top-[12%] opacity-35">
      <svg class="wave-svg" viewBox="0 0 1440 80" preserveAspectRatio="none">
        <path
          d="M0,42 C180,22 360,62 540,42 C720,22 900,62 1080,42 C1260,22 1350,52 1440,42"
          fill="none"
          stroke="rgba(230, 245, 248, 0.45)"
          stroke-width="2"
        />
        <path
          d="M0,60 C200,45 380,74 600,58 C820,42 1020,74 1240,58 C1340,50 1390,56 1440,60"
          fill="none"
          stroke="rgba(255, 214, 165, 0.35)"
          stroke-width="1.6"
        />
      </svg>
      <svg class="wave-svg" viewBox="0 0 1440 80" preserveAspectRatio="none">
        <path
          d="M0,42 C180,22 360,62 540,42 C720,22 900,62 1080,42 C1260,22 1350,52 1440,42"
          fill="none"
          stroke="rgba(230, 245, 248, 0.45)"
          stroke-width="2"
        />
        <path
          d="M0,60 C200,45 380,74 600,58 C820,42 1020,74 1240,58 C1340,50 1390,56 1440,60"
          fill="none"
          stroke="rgba(255, 214, 165, 0.35)"
          stroke-width="1.6"
        />
      </svg>
    </div>

    <div class="wave-track wave-medium-reverse top-[48%] opacity-40">
      <svg class="wave-svg" viewBox="0 0 1440 90" preserveAspectRatio="none">
        <path
          d="M0,46 C220,24 440,68 720,46 C1000,24 1220,68 1440,46 L1440,90 L0,90 Z"
          fill="rgba(12, 47, 63, 0.22)"
        />
        <path
          d="M0,46 C220,24 440,68 720,46 C1000,24 1220,68 1440,46"
          fill="none"
          stroke="rgba(218, 241, 247, 0.38)"
          stroke-width="1.8"
        />
      </svg>
      <svg class="wave-svg" viewBox="0 0 1440 90" preserveAspectRatio="none">
        <path
          d="M0,46 C220,24 440,68 720,46 C1000,24 1220,68 1440,46 L1440,90 L0,90 Z"
          fill="rgba(12, 47, 63, 0.22)"
        />
        <path
          d="M0,46 C220,24 440,68 720,46 C1000,24 1220,68 1440,46"
          fill="none"
          stroke="rgba(218, 241, 247, 0.38)"
          stroke-width="1.8"
        />
      </svg>
    </div>
  </div>
{:else}
  <!-- Lapisan ombak depan (lebih dekat ke layar, bergerak sedikit lebih cepat) -->
  <div
    class="pointer-events-none absolute inset-x-0 bottom-0 h-[34%] overflow-hidden"
    aria-hidden="true"
  >
    <!-- Ombak lapisan tengah -->
    <div class="wave-track wave-mid bottom-[22%] opacity-65">
      <svg class="wave-svg" viewBox="0 0 1440 120" preserveAspectRatio="none">
        <path
          d="M0,54 C180,26 360,82 540,54 C720,26 900,82 1080,54 C1260,26 1350,72 1440,54 L1440,120 L0,120 Z"
          fill="rgba(13, 46, 62, 0.36)"
        />
        <path
          d="M0,54 C180,26 360,82 540,54 C720,26 900,82 1080,54 C1260,26 1350,72 1440,54"
          fill="none"
          stroke="rgba(226, 246, 250, 0.45)"
          stroke-width="2.2"
        />
      </svg>
      <svg class="wave-svg" viewBox="0 0 1440 120" preserveAspectRatio="none">
        <path
          d="M0,54 C180,26 360,82 540,54 C720,26 900,82 1080,54 C1260,26 1350,72 1440,54 L1440,120 L0,120 Z"
          fill="rgba(13, 46, 62, 0.36)"
        />
        <path
          d="M0,54 C180,26 360,82 540,54 C720,26 900,82 1080,54 C1260,26 1350,72 1440,54"
          fill="none"
          stroke="rgba(226, 246, 250, 0.45)"
          stroke-width="2.2"
        />
      </svg>
    </div>

    <!-- Ombak lapisan paling depan dengan buih tipis -->
    <div class="wave-track wave-front bottom-0 opacity-80">
      <svg class="wave-svg" viewBox="0 0 1440 110" preserveAspectRatio="none">
        <path
          d="M0,48 C240,80 480,18 720,48 C960,78 1200,18 1440,48 L1440,110 L0,110 Z"
          fill="rgba(9, 34, 48, 0.52)"
        />
        <path
          d="M0,48 C240,80 480,18 720,48 C960,78 1200,18 1440,48"
          fill="none"
          stroke="rgba(240, 250, 252, 0.52)"
          stroke-width="2.4"
        />
      </svg>
      <svg class="wave-svg" viewBox="0 0 1440 110" preserveAspectRatio="none">
        <path
          d="M0,48 C240,80 480,18 720,48 C960,78 1200,18 1440,48 L1440,110 L0,110 Z"
          fill="rgba(9, 34, 48, 0.52)"
        />
        <path
          d="M0,48 C240,80 480,18 720,48 C960,78 1200,18 1440,48"
          fill="none"
          stroke="rgba(240, 250, 252, 0.52)"
          stroke-width="2.4"
        />
      </svg>
    </div>
  </div>
{/if}

<style>
  /*
    Setiap trek ombak terdiri dari 2 SVG identik berdampingan (lebar total 200%).
    Saat digeser -50% lalu kembali ke 0%, animasi ombak menyambung mulus tanpa patah.
  */
  .wave-track {
    position: absolute;
    left: 0;
    display: flex;
    width: 200%;
    height: 110px;
    will-change: transform;
  }

  .wave-svg {
    width: 50%;
    height: 100%;
    flex-shrink: 0;
  }

  /* Kecepatan berbeda tiap lapis menciptakan efek kedalaman laut (parallax) */
  .wave-slow {
    animation: geserOmbakKiri 22s linear infinite;
  }

  .wave-medium-reverse {
    animation: geserOmbakKanan 17s linear infinite;
  }

  .wave-mid {
    animation:
      geserOmbakKiri 13s linear infinite,
      alunNaikTurun 4.6s ease-in-out infinite;
  }

  .wave-front {
    animation:
      geserOmbakKanan 10s linear infinite,
      alunNaikTurun 3.8s ease-in-out infinite;
  }

  @keyframes geserOmbakKiri {
    from {
      transform: translate3d(0, 0, 0);
    }
    to {
      transform: translate3d(-50%, 0, 0);
    }
  }

  @keyframes geserOmbakKanan {
    from {
      transform: translate3d(-50%, 0, 0);
    }
    to {
      transform: translate3d(0, 0, 0);
    }
  }

  @keyframes alunNaikTurun {
    0%,
    100% {
      margin-bottom: 0px;
    }
    50% {
      margin-bottom: 6px;
    }
  }

  /* Matikan animasi ombak jika pengguna memilih reduced-motion */
  @media (prefers-reduced-motion: reduce) {
    .wave-track {
      animation: none;
    }
  }
</style>
