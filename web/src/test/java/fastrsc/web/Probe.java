package fastrsc.web;

import java.util.Map;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/** A staff route of the tests' own, which reads the database as every staff route does. */
@RestController
class Probe {

    private final Backend backend;

    Probe(Backend backend) {
        this.backend = backend;
    }

    @GetMapping("/api/staff/probe")
    Map<String, Object> probe() {
        return Map.of("name", backend.call(op -> op.accounts().lookup("Kestrel").username()));
    }
}
