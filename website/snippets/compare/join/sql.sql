SELECT o.order_id, c.name, o.amount
FROM orders o
LEFT JOIN customers c
  ON o.customer_id = c.customer_id;
