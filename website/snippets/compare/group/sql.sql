SELECT dept, SUM(salary) AS total
FROM employees
WHERE salary > 40000
GROUP BY dept
ORDER BY total DESC;
