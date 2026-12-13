/** The demo project of the browser mock (picture 1 of the proposal): order-service, with payment-service beside it. */
export const ROOT = "/demo/order-service";

const J = "src/main/java/com/acme/order";
export const FILES: Record<string, string> = {
  [`${J}/api/OrderController.java`]: `package com.acme.order.api;

import com.acme.order.service.OrderService;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.*;

@RestController
@RequestMapping("/api/orders")
public class OrderController {

    private final OrderService orderService;

    public OrderController(OrderService orderService) {
        this.orderService = orderService;
    }

    @GetMapping("/{id}")
    public ResponseEntity<OrderDto> get(@PathVariable Long id) {
        return orderService.findById(id)
                .map(ResponseEntity::ok)
                .orElse(ResponseEntity.notFound().build());
    }

    @PostMapping
    public ResponseEntity<OrderDto> create(@RequestBody CreateOrderRequest req) {
        var order = orderService.create(req.toCommand());
        return ResponseEntity.ok(order);
    }
}
`,
  [`${J}/api/CreateOrderRequest.java`]: `package com.acme.order.api;

public record CreateOrderRequest(Long customerId, java.util.List<Long> productIds) {
    public CreateOrderCommand toCommand() {
        return new CreateOrderCommand(customerId, productIds);
    }
}
`,
  [`${J}/service/OrderService.java`]: `package com.acme.order.service;

import org.springframework.stereotype.Service;

@Service
public class OrderService {

    /** Creates a new order and saves it to the database. */
    public OrderDto create(CreateOrderCommand cmd) {
        // TODO: check stock before saving
        var lines = cmd.productIds().stream()
                .map(id -> new OrderLine(id, 1))
                .toList();
        var total = pricing.total(lines);
        var order = new Order(cmd.customerId(), lines, total);
        orderRepository.save(order);
        return OrderDto.from(order);
    }
}
`,
  "src/main/resources/application.properties": `spring.application.name=order-service
server.port=8081
spring.datasource.url=jdbc:postgresql://localhost:5432/orders
spring.jpa.hibernate.ddl-auto=validate
# payment-service is called over HTTP
payment.base-url=http://localhost:8082
`,
  "src/main/resources/application-sit.properties": `server.port=8081
payment.base-url=https://payment.sit.example.internal
`,
  "http/orders.http": `@token = demo-token
@id = 42

### get an order
GET {{baseUrl}}/api/orders/{{id}}
Accept: application/json
Authorization: Bearer {{token}}

### create an order
POST {{baseUrl}}/api/orders
Content-Type: application/json

{
  "customerId": 7,
  "productIds": [1, 2]
}
`,
  "build.gradle": `plugins {
    id 'java'
    id 'org.springframework.boot' version '3.3.4'
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(17)
    }
}

dependencies {
    implementation 'org.springframework.boot:spring-boot-starter-web'
    compileOnly 'org.projectlombok:lombok'
    annotationProcessor 'org.projectlombok:lombok'
    testImplementation 'org.springframework.boot:spring-boot-starter-test'
}
`,
  "settings.gradle": "rootProject.name = 'order-service'\n",
  ".env": "ORDER_DB_PASSWORD=change-me\nPAYMENT_API_KEY=change-me\n",
  ".gitignore": "build/\n.gradle/\n.env\n",
  "src/test/java/com/acme/order/api/OrderControllerTest.java": `package com.acme.order.api;

import org.junit.jupiter.api.Test;

@SpringBootTest
@AutoConfigureMockMvc
class OrderControllerTest {

    @Autowired MockMvc mvc;

    @Test
    void getOrder_returns200() throws Exception {
        mvc.perform(get("/api/orders/1")).andExpect(status().isOk());
    }

    @Test
    void create_withoutCustomer_returns400() throws Exception {
        mvc.perform(post("/api/orders").content("{}"))
            .andExpect(status().isBadRequest());
    }

    @Test
    void create_returns201() throws Exception {
        mvc.perform(post("/api/orders").content(json))
            .andExpect(status().isCreated());
    }
}
`,
  "src/test/java/com/acme/order/OrderServiceTest.java": `package com.acme.order;

import org.junit.jupiter.api.Test;
import static org.junit.jupiter.api.Assertions.assertEquals;

class OrderServiceTest {
    @Test
    void createsAnOrder() {
        assertEquals(1, 1);
    }
}
`,
  "web/page.tsx": `export default function Page({ params }: { params: { id: string } }) {
  return <main className="order">Order {params.id}</main>;
}
`,
  "web/index.html": "<!doctype html>\n<html><body><div id=\"app\"></div></body></html>\n",
  "web/style.css": ".order { padding: 16px; color: #222; }\n",
};

/** Files with a git mark in the tree. */
export const GIT_MARKS: Record<string, string> = {
  [`${J}/api/OrderController.java`]: "M",
  [`${J}/api/CreateOrderRequest.java`]: "A",
  "src/main/resources/application.properties": "M",
};

export const RECENT = [
  { path: "/demo/order-service", name: "order-service", opened_at: "2026-12-11 19:30" },
  { path: "/demo/payment-service", name: "payment-service", opened_at: "2026-12-11 09:12" },
];
