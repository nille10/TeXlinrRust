import controller.ClipboardXML;
import controller.OutlineController;
import model.*;
import model.columns.Column;
import model.image.ImageEntry;
import model.source.BibtexWriter;
import view.MainWindow;

import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

/** Erzeugt Referenzausgaben der Java-Version. Argumente: eingabe ausgabeordner [schlüssel=wert ...] */
public class Harness {
    public static void main(String[] args) throws Exception {
        Path input = Path.of(args[0]).toAbsolutePath();
        Path out = Path.of(args[1]).toAbsolutePath();
        Map<String, String> opts = new HashMap<>();
        for (int i = 2; i < args.length; i++) {
            String[] kv = args[i].split("=", 2);
            opts.put(kv[0], kv[1]);
        }
        Files.createDirectories(out);
        final MainWindow[] holder = new MainWindow[1];
        javax.swing.SwingUtilities.invokeAndWait(() -> holder[0] = new MainWindow());
        MainWindow mw = holder[0];
        javax.swing.SwingUtilities.invokeAndWait(() -> {
            try {
                OutlineController oc = mw.getOutlineController();
                oc.deleteAllColumns();
                if (input.toString().endsWith(".json")) {
                    new JSONParser(oc).importJson(input.toFile());
                } else {
                    new XMLParser(oc).importXML(input.toFile());
                }
                LatexSettings s = oc.getLatexSettings();
                if (!opts.isEmpty()) {
                    s = new LatexSettings(
                            opts.containsKey("mode") ? LatexExportMode.valueOf(opts.get("mode")) : s.mode(),
                            opts.containsKey("coverPage") ? Boolean.parseBoolean(opts.get("coverPage")) : s.coverPage(),
                            s.metadata(),
                            opts.containsKey("pageWidth") ? Integer.parseInt(opts.get("pageWidth")) : s.pageWidth(),
                            opts.getOrDefault("pageUnit", s.pageUnit()),
                            opts.containsKey("pageBreakMode") ? PageBreakMode.valueOf(opts.get("pageBreakMode")) : s.pageBreakMode(),
                            opts.containsKey("showPageNumbers") ? Boolean.parseBoolean(opts.get("showPageNumbers")) : s.showPageNumbers(),
                            opts.getOrDefault("logo", s.logoLabel()));
                    oc.setLatexSettings(s);
                }
                Path build = out.resolve("build");
                new LATEXParser(oc, mw, oc.getTreeModel(), mw.getImageLibrary()).exportTo(build.resolve("main.tex"));
                Files.writeString(out.resolve("project.xml"), new XMLParser(oc).toXMLString(oc.getTreeModel()));
                Files.writeString(out.resolve("project.json"), new JSONParser(oc).toJsonString(oc.getTreeModel()));
                List<OutlineNode> top = new ArrayList<>();
                OutlineNode root = oc.getRootNode();
                for (int i = 0; i < root.getChildCount(); i++) top.add((OutlineNode) root.getChildAt(i));
                Files.writeString(out.resolve("clipboard.xml"), ClipboardXML.serialize(top, oc.getSpalten()));
                Files.writeString(out.resolve("bibtex-all.bib"), BibtexWriter.write(oc.getSources()));
                StringBuilder figs = new StringBuilder();
                for (ImageEntry e : mw.getImageLibrary().getEntries()) {
                    figs.append("== ").append(e.getFileName()).append('\n').append(e.toLatex());
                }
                Files.writeString(out.resolve("figures.txt"), figs.toString());
            } catch (Exception e) {
                throw new RuntimeException(e);
            }
        });
        System.exit(0);
    }
}
