// The lines whose FNV-1a 64 and length src/tim_sort.rs (java_vectors) holds: java TimSortVectors.java
import java.util.*;
public class TimSortVectors {
  public static void main(String[] a) {
    long seed = 42;
    StringBuilder out = new StringBuilder();
    int[] sizes = {5, 20, 31, 32, 40, 64, 100, 300, 1000, 3000};
    for (int s : sizes) for (int rep = 0; rep < 20; rep++) {
      List<int[]> l = new ArrayList<>();
      for (int i = 0; i < s; i++) { seed = seed * 6364136223846793005L + 1442695040888963407L; l.add(new int[]{(int)((seed >>> 33) % 17) - 8, (int)((seed >>> 13) % 17) - 8, i}); }
      String res;
      try {
        l.sort((p, q) -> {
          int adx = p[0], ady = p[1], bdx = q[0], bdy = q[1];
          if (adx < 0 && bdx >= 0) return -1;
          if (adx >= 0 && bdx < 0) return 1;
          if (adx == 0 && bdx == 0) { if (ady >= 0 || bdy >= 0) return ady - bdy; return bdy - ady; }
          int det = adx * bdy - bdx * ady;
          if (det < 0) return -1; if (det > 0) return 1;
          return (adx*adx+ady*ady) - (bdx*bdx+bdy*bdy);
        });
        StringBuilder b = new StringBuilder();
        for (int[] p : l) b.append(p[2]).append(',');
        res = b.toString();
      } catch (IllegalArgumentException e) { res = "CONTRACT"; }
      out.append(s).append(' ').append(res).append('\n');
    }
    System.out.print(out);
  }
}
