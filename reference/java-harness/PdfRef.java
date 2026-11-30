import java.nio.file.Path;
import service.LatexCompiler;

/** Kompiliert eine main.tex mit dem Compiler der Java-Version und gibt Ergebnis und Fehler aus. */
public class PdfRef {
    public static void main(String[] args) throws Exception {
        LatexCompiler.Result r = new LatexCompiler().compile(Path.of(args[0]));
        System.out.println(r.success() ? "OK" : "FEHLER");
        for (String e : r.errors()) System.out.println(e);
    }
}
